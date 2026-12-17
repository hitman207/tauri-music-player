# Vault Password Manager Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a pure-Rust Windows desktop password manager that keeps every entry in one Argon2id-encrypted, authenticated vault file and never persists plaintext.

**Architecture:** A single Rust crate split into pure, UI-independent modules (`models`, `crypto`, `storage`, `generator`, `session`) and a thin `eframe`/`egui` shell (`app`, `main`). The vault is a versioned binary envelope: header (magic, version, KDF params, salt), a fresh random nonce, and XChaCha20-Poly1305 ciphertext of a JSON `VaultData`. The derived key lives only in memory in a `Zeroizing` container and is dropped on lock.

**Tech Stack:** Rust 1.100+, `eframe`/`egui` 0.29, `argon2` 0.5, `chacha20poly1305` 0.10, `rand` 0.8, `zeroize` 1, `serde` 1 + `serde_json` 1, `uuid` 1 (v4), `arboard` 3, `dirs` 5, `thiserror` 1, `tempfile` 3 (dev).

**Spec:** `docs/superpowers/specs/2026-12-17-password-manager-design.md`

## Global Constraints

- Pure Rust only: no JavaScript, no webview, no Tauri, no Electron, no network calls.
- Default KDF params: `m_cost = 65536` (64 MiB), `t_cost = 3`, `p_cost = 4`, 16-byte random salt.
- Cipher is XChaCha20-Poly1305 with a fresh 24-byte random nonce on **every** write.
- File magic is `VLT1`; version is `1`. Any other magic/version must be rejected.
- The master password is never stored after derivation; only the `Zeroizing<[u8; 32]>` key is retained, and only while unlocked.
- Vault writes are atomic: write a sibling temp file, then rename over the target.
- Default idle timeout is 5 minutes; default clipboard clear delay is 15 seconds.
- All tests run with `cargo test` and use temp directories — never the real config directory.

## Review Focus

- **Tampered or truncated vault file** → unlock must fail safely, never panic or load partial data. Pin with the tamper/truncation tests in Task 2.
- **Wrong master password** → must leave the app locked and reveal no entries. Pin with the wrong-password test in Task 2.
- **Create over an existing vault** → must refuse, never overwrite. Pin with the overwrite test in Task 3.
- **Idle auto-lock** → key and entries must be dropped after the timeout. Pin with the session tests in Task 5.
- **Generated passwords** → must contain only enabled character classes and meet the requested length. Pin with the generator tests in Task 4.

---

### Task 1: Crate scaffold and data models

**Files:**
- Create: `vault/Cargo.toml`
- Create: `vault/src/models.rs`
- Test: `vault/src/models.rs` (`#[cfg(test)]` module)

**Interfaces:**
- Produces: `models::Entry { id, title, username, password, url, notes, created_at, updated_at }`, `Entry::new(title, username, password, url, notes) -> Self`, `models::VaultData { version: u16, entries: Vec<Entry> }` with `Serialize + Deserialize + Default + Clone + PartialEq`. `created_at`/`updated_at` are unix seconds (`u64`).

- [ ] **Step 1: Create `vault/Cargo.toml`**

```toml
[package]
name = "vault"
version = "0.1.0"
edition = "2021"

[dependencies]
eframe = "0.29"
argon2 = "0.5"
chacha20poly1305 = "0.10"
rand = "0.8"
zeroize = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
uuid = { version = "1", features = ["v4", "serde"] }
arboard = "3"
dirs = "5"
thiserror = "1"

[dev-dependencies]
tempfile = "3"
```

Run: `cd vault; cargo fetch`
Expected: all crates resolve and download without error.

- [ ] **Step 2: Write the failing model tests** in `vault/src/models.rs`

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_new_sets_fields_and_timestamps() {
        let e = Entry::new("GitHub".into(), "alice".into(), "s3cret".into(), "https://github.com".into(), "".into());
        assert_eq!(e.title, "GitHub");
        assert_eq!(e.username, "alice");
        assert_eq!(e.password, "s3cret");
        assert!(e.created_at > 0);
        assert_eq!(e.created_at, e.updated_at);
        assert!(!e.id.is_empty());
    }

    #[test]
    fn vault_data_json_roundtrip_preserves_all_fields() {
        let mut d = VaultData::default();
        d.entries.push(Entry::new("t".into(), "u".into(), "p".into(), "url".into(), "note".into()));
        let json = serde_json::to_string(&d).unwrap();
        let back: VaultData = serde_json::from_str(&json).unwrap();
        assert_eq!(back, d);
        assert_eq!(back.entries[0].password, "p");
    }
}
```

(Add `mod models;` to `vault/src/main.rs` with a `fn main() {}` placeholder so tests compile.)

- [ ] **Step 3: Run tests to verify they fail**

Run: `cd vault; cargo test models::tests -- --nocapture`
Expected: FAIL — `Entry`/`VaultData` not defined.

- [ ] **Step 4: Implement `vault/src/models.rs`**

Define `Entry` with `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]` and the exact fields above. `Entry::new` generates `id` with `Uuid::new_v4().to_string()` and sets both timestamps from `SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()`. Define `VaultData` with `#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]`, `version: 1` on construction (`Default` gives 0 — so implement `Default` manually to set `version: 1`) and `entries: Vec::new()`.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cd vault; cargo test models::tests`
Expected: PASS (2 tests).

- [ ] **Step 6: Commit**

```bash
git add vault/Cargo.toml vault/src/main.rs vault/src/models.rs
git commit -m "scaffold vault crate and data models"
```

---

### Task 2: Crypto core — KDF, encryption, vault file format

**Files:**
- Create: `vault/src/crypto.rs`
- Test: `vault/src/crypto.rs` (`#[cfg(test)]` module)

**Interfaces:**
- Consumes: `models::VaultData` (Task 1).
- Produces: `crypto::{KdfParams, VaultError, derive_key, create_file, open_file, save_file, rekey_file}`.
  - `KdfParams { m_cost: u32, t_cost: u32, p_cost: u32, salt: [u8; 16] }`, `KdfParams::recommended() -> Self` (random salt).
  - `derive_key(master: &str, params: &KdfParams) -> Result<Zeroizing<[u8; 32]>, VaultError>`
  - `create_file(master: &str, params: &KdfParams, data: &VaultData) -> Result<Vec<u8>, VaultError>`
  - `open_file(master: &str, bytes: &[u8]) -> Result<(KdfParams, Zeroizing<[u8; 32]>, VaultData), VaultError>`
  - `save_file(key: &[u8; 32], params: &KdfParams, data: &VaultData) -> Result<Vec<u8>, VaultError>`
  - `rekey_file(data: &VaultData, new_master: &str, new_params: &KdfParams) -> Result<Vec<u8>, VaultError>`
  - `VaultError` variants: `TooShort, BadMagic, UnsupportedVersion(u16), BadParams, DecryptFailed, Serialize(String), Io(std::io::Error), AlreadyExists` with `thiserror`.

- [ ] **Step 1: Write the failing crypto tests** in `vault/src/crypto.rs`

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Entry, VaultData};

    fn sample() -> VaultData {
        let mut d = VaultData::default();
        d.entries.push(Entry::new("Site".into(), "user".into(), "hunter2".into(), "https://x".into(), "note".into()));
        d
    }

    #[test]
    fn create_open_roundtrip_preserves_data_and_params() {
        let params = KdfParams::recommended();
        let file = create_file("master", &params, &sample()).unwrap();
        let (got_params, _key, data) = open_file("master", &file).unwrap();
        assert_eq!(got_params, params);
        assert_eq!(data, sample());
    }

    #[test]
    fn wrong_master_fails() {
        let file = create_file("master", &KdfParams::recommended(), &sample()).unwrap();
        assert!(open_file("wrong", &file).is_err());
    }

    #[test]
    fn tampered_ciphertext_fails() {
        let mut file = create_file("master", &KdfParams::recommended(), &sample()).unwrap();
        let last = file.len() - 1;
        file[last] ^= 0x01;
        assert!(matches!(open_file("master", &file), Err(VaultError::DecryptFailed)));
    }

    #[test]
    fn truncated_file_fails_without_panic() {
        let file = create_file("master", &KdfParams::recommended(), &sample()).unwrap();
        let cut = file.len() - 5;
        assert!(open_file("master", &file[..cut]).is_err());
    }

    #[test]
    fn bad_magic_and_version_are_rejected() {
        let mut file = create_file("master", &KdfParams::recommended(), &sample()).unwrap();
        file[0] = b'X';
        assert!(matches!(open_file("master", &file), Err(VaultError::BadMagic)));
        let mut file2 = create_file("master", &KdfParams::recommended(), &sample()).unwrap();
        file2[4..6].copy_from_slice(&99u16.to_le_bytes());
        assert!(matches!(open_file("master", &file2), Err(VaultError::UnsupportedVersion(99))));
    }

    #[test]
    fn save_uses_new_nonce() {
        let params = KdfParams::recommended();
        let file1 = create_file("master", &params, &sample()).unwrap();
        let (_p, key, _) = open_file("master", &file1).unwrap();
        let file2 = save_file(&key, &params, &sample()).unwrap();
        assert_ne!(&file1[34..58], &file2[34..58]); // nonce differs
        assert_eq!(open_file("master", &file2).unwrap().2, sample());
    }

    #[test]
    fn rekey_allows_new_master_only() {
        let params = KdfParams::recommended();
        let file = rekey_file(&sample(), "new-master", &params).unwrap();
        assert!(open_file("new-master", &file).is_ok());
        assert!(open_file("master", &file).is_err());
    }

    #[test]
    fn derive_key_is_deterministic_for_same_params() {
        let p = KdfParams::recommended();
        assert_eq!(&*derive_key("m", &p).unwrap(), &*derive_key("m", &p).unwrap());
        assert_ne!(&*derive_key("m", &p).unwrap(), &*derive_key("n", &p).unwrap());
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd vault; cargo test crypto::tests`
Expected: FAIL — module/items not defined.

- [ ] **Step 3: Implement `vault/src/crypto.rs`**

Add `mod crypto;` and `mod models;` to `main.rs`. Define constants `MAGIC: [u8; 4] = [b'V', b'L', b'T', b'1']`, `VERSION: u16 = 1`, `SALT_LEN = 16`, `NONCE_LEN = 24`, `KEY_LEN = 32`.

File layout (34-byte header): `MAGIC (4) | VERSION (2, LE) | m_cost (4 LE) | t_cost (4 LE) | p_cost (4 LE) | salt (16) | nonce (24) | ciphertext`.

`derive_key`: `argon2::Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(m_cost, t_cost, p_cost, Some(32)).map_err(|_| VaultError::BadParams)?)` then `hash_password_into(master.as_bytes(), &params.salt, &mut out)`, returning `Zeroizing::new(out)`.

Implementation notes for the public functions:
- `create_file`: serialize `data` to JSON with `serde_json::to_vec`, generate a random nonce with `rand::rngs::OsRng` + `RngCore`, encrypt with `XChaCha20Poly1305::new_from_slice(key)` and `encrypt(nonce, plaintext, None)`, append ciphertext to header+nonce.
- `open_file`: validate length, magic, version, parse params, reject `m_cost == 0 || t_cost == 0 || p_cost == 0`, derive key, decrypt, deserialize JSON. Map AEAD/decrypt/JSON failures to `VaultError::DecryptFailed`.
- `save_file`: same as `create_file` but uses the supplied key and params, generating a new nonce.
- `rekey_file`: serialize `data`, derive a new key from `new_master`/`new_params`, encrypt.
- All SHA/AEAD keys use `zeroize` containers where held; the nonce is random per call.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd vault; cargo test crypto::tests`
Expected: PASS (8 tests). Note Argon2 at 64 MiB × several tests may take a few seconds.

- [ ] **Step 5: Commit**

```bash
git add vault/src/main.rs vault/src/crypto.rs
git commit -m "add vault crypto core with authenticated encryption"
```

---

### Task 3: Vault storage — atomic create/load/save/rekey

**Files:**
- Create: `vault/src/storage.rs`
- Test: `vault/src/storage.rs` (`#[cfg(test)]` module)

**Interfaces:**
- Consumes: `crypto::{KdfParams, VaultError, create_file, open_file, save_file, rekey_file}`, `models::VaultData`.
- Produces: `storage::{SessionData, VaultStore}`.
  - `SessionData { params: KdfParams, key: Zeroizing<[u8; 32]>, data: VaultData }`
  - `VaultStore::new(path: PathBuf) -> Self`, `VaultStore::default_path() -> PathBuf`
  - `exists(&self) -> bool`
  - `create(&self, master: &str) -> Result<(), VaultError>`
  - `open(&self, master: &str) -> Result<SessionData, VaultError>`
  - `save(&self, session: &SessionData) -> Result<(), VaultError>`
  - `change_master(&self, session: &mut SessionData, old_master: &str, new_master: &str) -> Result<(), VaultError>`

- [ ] **Step 1: Write the failing storage tests** in `vault/src/storage.rs`

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Entry;

    fn store() -> (tempfile::TempDir, VaultStore) {
        let dir = tempfile::tempdir().unwrap();
        (dir, VaultStore::new(dir.path().join("vault.vlt")))
    }

    #[test]
    fn create_then_open_roundtrips() {
        let (_d, s) = store();
        assert!(!s.exists());
        s.create("master").unwrap();
        assert!(s.exists());
        let session = s.open("master").unwrap();
        assert!(session.data.entries.is_empty());
    }

    #[test]
    fn create_refuses_to_overwrite() {
        let (_d, s) = store();
        s.create("master").unwrap();
        assert!(matches!(s.create("other"), Err(VaultError::AlreadyExists)));
        assert!(s.open("master").is_ok());
    }

    #[test]
    fn save_persists_changes() {
        let (_d, s) = store();
        s.create("master").unwrap();
        let mut session = s.open("master").unwrap();
        session.data.entries.push(Entry::new("t".into(), "u".into(), "p".into(), "".into(), "".into()));
        s.save(&session).unwrap();
        assert_eq!(s.open("master").unwrap().data.entries.len(), 1);
    }

    #[test]
    fn change_master_replaces_key() {
        let (_d, s) = store();
        s.create("old").unwrap();
        let mut session = s.open("old").unwrap();
        s.change_master(&mut session, "old", "new").unwrap();
        assert!(s.open("new").is_ok());
        assert!(s.open("old").is_err());
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd vault; cargo test storage::tests`
Expected: FAIL — module/items not defined.

- [ ] **Step 3: Implement `vault/src/storage.rs`**

Add `mod storage;` to `main.rs`.
- `default_path`: `dirs::config_dir().unwrap_or_default().join("vault").join("vault.vlt")`.
- `create`: if `self.exists()` return `Err(AlreadyExists)`; `create_file(master, &KdfParams::recommended(), &VaultData::default())`; `create_dir_all` on parent; write atomically.
- `open`: `std::fs::read(&self.path)?`, then `crypto::open_file(master, &bytes)` and build `SessionData`.
- `save`: `crypto::save_file(&session.key, &session.params, &session.data)`; atomic write.
- `change_master`: verify `old_master` by calling `self.open(old_master)?` (discard result); generate `new_params = KdfParams::recommended()`; `rekey_file(&session.data, new_master, &new_params)`; atomic write; then update `session.params` and `session.key` by opening the new file with `new_master` and assigning its key/params.
- Atomic write helper: `let tmp = self.path.with_extension("vlt.tmp"); std::fs::write(&tmp, bytes)?; std::fs::rename(&tmp, &self.path)?;` (on Windows, rename over an existing file may fail — remove the target first if rename fails).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd vault; cargo test storage::tests`
Expected: PASS (4 tests).

- [ ] **Step 5: Commit**

```bash
git add vault/src/main.rs vault/src/storage.rs
git commit -m "add atomic vault storage and master password change"
```

---

### Task 4: Password generator

**Files:**
- Create: `vault/src/generator.rs`
- Test: `vault/src/generator.rs` (`#[cfg(test)]` module)

**Interfaces:**
- Produces: `generator::{PasswordOptions, GeneratorError, generate}`.
  - `PasswordOptions { length: usize, uppercase: bool, lowercase: bool, digits: bool, symbols: bool }` with `Default` = length 20, all four true.
  - `GeneratorError::{NoClasses, TooShort { min: usize }}` (derive `PartialEq`).
  - `generate(opts: &PasswordOptions) -> Result<String, GeneratorError>`.

- [ ] **Step 1: Write the failing generator tests** in `vault/src/generator.rs`

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_password_has_requested_length() {
        assert_eq!(generate(&PasswordOptions::default()).unwrap().len(), 20);
    }

    #[test]
    fn digits_only_contains_no_letters() {
        let o = PasswordOptions { length: 12, uppercase: false, lowercase: false, digits: true, symbols: false };
        let p = generate(&o).unwrap();
        assert_eq!(p.len(), 12);
        assert!(p.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn each_enabled_class_is_represented() {
        let o = PasswordOptions::default();
        let p = generate(&o).unwrap();
        assert!(p.chars().any(|c| c.is_ascii_uppercase()));
        assert!(p.chars().any(|c| c.is_ascii_lowercase()));
        assert!(p.chars().any(|c| c.is_ascii_digit()));
        assert!(p.chars().any(|c| "!@#$%^&*()-_=+[]{}".contains(c)));
    }

    #[test]
    fn disabled_classes_never_appear() {
        let o = PasswordOptions { length: 30, uppercase: false, lowercase: true, digits: false, symbols: false };
        let p = generate(&o).unwrap();
        assert!(p.chars().all(|c| c.is_ascii_lowercase()));
    }

    #[test]
    fn invalid_options_are_rejected() {
        let none = PasswordOptions { length: 10, uppercase: false, lowercase: false, digits: false, symbols: false };
        assert_eq!(generate(&none), Err(GeneratorError::NoClasses));
        let short = PasswordOptions { length: 2, uppercase: true, lowercase: true, digits: true, symbols: true };
        assert_eq!(generate(&short), Err(GeneratorError::TooShort { min: 4 }));
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd vault; cargo test generator::tests`
Expected: FAIL — module/items not defined.

- [ ] **Step 3: Implement `vault/src/generator.rs`**

Add `mod generator;` to `main.rs`. Character classes: uppercase `A-Z`, lowercase `a-z`, digits `0-9`, symbols `!@#$%^&*()-_=+[]{}`. With `rand::rngs::OsRng` + `SliceRandom`/`Rng`: count enabled classes `n`; if `n == 0` return `NoClasses`; if `opts.length < n` return `TooShort { min: n }`; pick one char from each enabled class, fill remaining slots from the combined enabled charset, then `shuffle` the result. Never use `rand::thread_rng` for the final values — use `OsRng`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd vault; cargo test generator::tests`
Expected: PASS (5 tests).

- [ ] **Step 5: Commit**

```bash
git add vault/src/main.rs vault/src/generator.rs
git commit -m "add CSPRNG password generator"
```

---

### Task 5: Session state and idle lock

**Files:**
- Create: `vault/src/session.rs`
- Test: `vault/src/session.rs` (`#[cfg(test)]` module)

**Interfaces:**
- Consumes: `storage::SessionData` (Task 3).
- Produces: `session::Session`.
  - `Session::new() -> Self`, `is_unlocked(&self) -> bool`, `unlock(&mut self, data: SessionData)`, `lock(&mut self)`, `data(&self) -> Option<&SessionData>`, `data_mut(&mut self) -> Option<&mut SessionData>`, `touch(&mut self)`, `idle_elapsed(&self, now: Instant) -> Duration`.

- [ ] **Step 1: Write the failing session tests** in `vault/src/session.rs`

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn starts_locked() {
        let s = Session::new();
        assert!(!s.is_unlocked());
        assert!(s.data().is_none());
    }

    #[test]
    fn lock_drops_session_data() {
        let mut s = Session::new();
        // build a SessionData directly using a zero key and default data
        let d = crate::storage::SessionData {
            params: crate::crypto::KdfParams::recommended(),
            key: zeroize::Zeroizing::new([0u8; 32]),
            data: crate::models::VaultData::default(),
        };
        s.unlock(d);
        assert!(s.is_unlocked());
        s.lock();
        assert!(!s.is_unlocked());
        assert!(s.data().is_none());
    }

    #[test]
    fn touch_resets_idle_clock() {
        let mut s = Session::new();
        let t0 = Instant::now();
        std::thread::sleep(Duration::from_millis(20));
        s.touch();
        assert!(s.idle_elapsed(t0) < Duration::from_millis(20));
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd vault; cargo test session::tests`
Expected: FAIL — module/items not defined.

- [ ] **Step 3: Implement `vault/src/session.rs`**

Add `mod session;` to `main.rs`. `Session { data: Option<SessionData>, last_activity: Instant }`. `unlock` replaces `data` and calls `touch`. `lock` sets `data = None` (dropping the `Zeroizing` key) and calls `touch`. `touch` sets `last_activity = Instant::now()`. `idle_elapsed(now)` returns `now.saturating_duration_since(self.last_activity)`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd vault; cargo test session::tests`
Expected: PASS (3 tests).

- [ ] **Step 5: Commit**

```bash
git add vault/src/main.rs vault/src/session.rs
git commit -m "add lockable session state with idle tracking"
```

---

### Task 6: egui shell — lock screen, entry UI, clipboard, idle timeout

**Files:**
- Modify: `vault/src/main.rs` (real entry point)
- Create: `vault/src/app.rs`
- Verify: `cargo build` and a manual launch smoke check

**Interfaces:**
- Consumes: `storage::VaultStore`, `session::Session`, `models::{Entry, VaultData}`, `generator::{PasswordOptions, generate}`.
- Produces: `app::VaultApp` implementing `eframe::App`; `fn new() -> Self`.

- [ ] **Step 1: Implement `vault/src/app.rs` (shell, lock/unlock, idle)**

Add `mod app;` to `main.rs`. Define `const IDLE_TIMEOUT: Duration = Duration::from_secs(300); const CLIPBOARD_CLEAR: Duration = Duration::from_secs(15);`

`VaultApp { store: VaultStore, session: Session, master_input: String, confirm_input: String, error: Option<String>, search: String, selected_id: Option<String>, reveal: bool, clipboard_clear_at: Option<Instant> }`.

`new()` uses `VaultStore::new(VaultStore::default_path())`.

In `update(ctx)`:
- If `session.is_unlocked()` and `session.idle_elapsed(Instant::now()) >= IDLE_TIMEOUT`, call `session.lock()`, clear `selected_id`/`reveal`, set a status message.
- If `clipboard_clear_at` elapsed, spawn a thread that clears the clipboard and reset it.
- Render either the locked screen or the unlocked UI (Task 6 step 2).

Locked screen:
- If `!store.exists()`: "Create vault" form with master + confirm fields; show error if they differ or are empty; on submit `store.create(&master)`, then `session.unlock(store.open(&master)?)`.
- Else: "Unlock" form with master field; on submit `store.open(&master)` → `session.unlock(...)`; on error show "Wrong master password or corrupted vault".

Use `egui::TextEdit::singleline(...).password(true)` for master fields. Every interaction calls `session.touch()`.

- [ ] **Step 2: Add entry management UI in `vault/src/app.rs`**

Unlocked layout — `egui::SidePanel::left` for the list, central panel for detail:
- Left: search box filtering entries by `title`/`username`/`url` (case-insensitive); clickable rows showing `title` and `username` only (never passwords). "+ New" button creates a blank `Entry` and selects it.
- Right/detail: editable fields for title, username, url, notes; password shown masked with a "Reveal" toggle. Buttons: "Copy" (copies password via `arboard` and sets `clipboard_clear_at`), "Generate" (uses `generator::generate` with `PasswordOptions::default()` and fills the password field), "Delete" (removes from `session.data_mut().entries`, clears selection), "Save" (updates `updated_at`, calls `store.save(session.data().unwrap()...)`), "Lock", "Change master password" (dialog with old + new + confirm).
- All mutations call `session.touch()` and persist immediately via `if let Some(data) = self.session.data() { let _ = self.store.save(data); }` (the signature is `save(&self, session: &SessionData)`).

Clipboard helper: `fn copy_password(&mut self, value: String)` spawns a detached thread that creates `arboard::Clipboard::new()`, calls `set_text`, sleeps `CLIPBOARD_CLEAR`, then `set_text("")`. Wrap in `std::thread::spawn` and ignore errors (show an error in UI if clipboard init fails by having the thread send a result over a channel — optional).

- [ ] **Step 3: Replace `main.rs` with the real entry point**

```rust
mod app;
mod crypto;
mod generator;
mod models;
mod session;
mod storage;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([960.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native("Vault", options, Box::new(|_cc| Ok(Box::new(app::VaultApp::new()))))
}
```

- [ ] **Step 4: Verify it builds and tests still pass**

Run: `cd vault; cargo build`
Expected: builds with no errors. Then run `cd vault; cargo test` — expect all previous tests PASS.

- [ ] **Step 5: Smoke test the running app**

Run: `cd vault; cargo run`
Expected: a window opens showing the "Create vault" screen. Create a vault, add an entry, copy its password, and lock it. Confirm the entry list never shows plaintext passwords. Close the app.

- [ ] **Step 6: Commit**

```bash
git add vault/src/main.rs vault/src/app.rs
git commit -m "add egui vault UI with lock, CRUD, generator and clipboard"
```

---

### Task 7: Final verification and docs

**Files:**
- Modify: `vault/README.md` (create)
- Verify: full test suite + release build

- [ ] **Step 1: Write `vault/README.md`**

Document: what the app is, how to run (`cargo run`), where the vault is stored (`dirs::config_dir()/vault/vault.vlt`), the security model (Argon2id 64 MiB / XChaCha20-Poly1305 / fresh nonce / zeroized key / 5-minute idle lock), and the explicit non-goals (no cloud, no browser, no sharing).

- [ ] **Step 2: Run the full verification suite**

Run: `cd vault; cargo test --all-targets` then `cargo build --release`
Expected: all tests PASS; release binary builds at `vault/target/release/vault.exe`.

- [ ] **Step 3: Commit**

```bash
git add vault/README.md
git commit -m "document vault usage and security model"
```
