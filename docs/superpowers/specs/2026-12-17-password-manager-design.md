# Design: Local Desktop Password Manager ("Vault")

Date: 2026-12-17

## Intent and why

The user wants a password manager that runs entirely on their own machine, whose
defining quality is being **safe**. There is no account, no cloud, and no sync:
the whole product is one encrypted file the user controls. "Safe" means the
secrets are hard to extract from a stolen file, tampering is detected, and
plaintext is never persisted to disk or needlessly left in memory.

The user chose a **pure Rust desktop app** over Tauri/Electron: one language and
no browser engine at all, keeping the attack surface as small as possible.

## Goals

- Store login entries (title, username, password, URL, notes) in a single local
  encrypted vault file.
- Unlock with a master password; derive the encryption key with Argon2id.
- Authenticated encryption so any modification to the file is detected.
- Auto-lock on idle, manual lock, and lock on app start.
- Strong built-in password generator (CSPRNG).
- Copy a password to clipboard with automatic clearing.
- Change the master password (re-encrypt the vault).
- Zero network calls and no telemetry.

## Non-goals

- No cloud sync, accounts, or multi-device support.
- No browser extension or autofill.
- No sharing/export of plaintext passwords.
- No mobile app.

## Anti-goals (what would make this a failure)

- Writing plaintext passwords (or the key) to disk, logs, or crash dumps.
- Using a fast hash (SHA/MD5) or a raw password as the encryption key.
- Unauthenticated encryption (ciphertext that can be altered undetected).
- Leaving the vault unlocked indefinitely with no idle lock.

## Constraints

- Must build with the already-installed Rust/cargo toolchain on Windows.
- Pure Rust: no JavaScript, no webview, no Tauri, no Electron.
- Keep security-critical logic in plain, auditable modules independent of the UI.

## Approaches considered

1. **Pure Rust GUI (eframe/egui) — CHOSEN.** Single language, no browser engine,
   smallest possible attack surface, builds with cargo alone. egui is immediate
   mode and quick to reach a usable, conventional desktop window. Tradeoff:
   immediate-mode UI code is more verbose than HTML/CSS and styling is limited.
   The user explicitly chose this over Tauri.

2. **Tauri v2 (Rust core + Svelte UI).** Polished UI with a smaller surface than
   Electron, but introduces a webview and an IPC boundary. Not chosen.

3. **Electron (JS/TS).** Bundles Chromium and puts crypto in JS — largest attack
   surface. Rejected.

## The design

### Project layout

New pure-Rust project at `E:\Ai\projects\vault\`:

```
vault/
  Cargo.toml
  src/
    main.rs       # app entry, eframe runner
    app.rs        # VaultApp: UI states, lock/unlock flow, idle timer
    crypto.rs     # KDF, AEAD, vault file read/write  (no UI deps)
    models.rs     # Entry, VaultData, timestamps
  tests/          # integration tests for vault + generator
```

Key crates: `eframe`/`egui` (GUI), `argon2` (KDF), `chacha20poly1305` (AEAD),
`rand` (CSPRNG), `zeroize` (key wiping), `serde`/`serde_json` (vault payload),
`uuid` (entry ids), `arboard` (clipboard), `dirs` (config path).

### Vault file format (`vault.vlt`, in the OS config directory)

Binary, versioned envelope:

```
magic "VLT1" (4 bytes) | version u16 | m_cost u32 | t_cost u32 | p_cost u32
| salt (16 bytes) | nonce (24 bytes) | ciphertext
```

- Key: `Argon2id(master, salt, m_cost, t_cost, p_cost) -> 32 bytes`.
  Defaults: m_cost = 64 MiB, t_cost = 3, p_cost = 4, salt = 16 random bytes.
- Cipher: XChaCha20-Poly1305 (AEAD) with a fresh random 24-byte nonce for every
  write. Params and salt are stored so the vault can be unlocked later and so
  the KDF cost can be raised on master-password change.
- Plaintext is JSON: `{ version, entries: [ { id, title, username, password,
  url, notes, created_at, updated_at } ] }`.
- File is written atomically (temp file + rename) to avoid corruption on crash.

### Runtime model

- `VaultApp` holds a `Session`: `Locked` or `Unlocked { key, entries }`.
  The key is held in a `zeroize`-backed container and wiped on lock.
- On startup the app always starts locked; a vault file may or may not exist.
- Create vault: choose + confirm master password; refuse to overwrite an
  existing vault. Unlock: wrong password leaves the app locked.
- Every interaction resets an idle timer; when unlocked and the idle timeout
  elapses (default 5 minutes, configurable), the app locks and wipes the key.
- Passwords are shown masked by default with a temporary reveal toggle.
- Clipboard copy writes the password with `arboard` and clears it after a short
  delay (default 15 seconds).

### Modules and boundaries

- `crypto.rs` has no UI dependency and exposes: create/init, unlock, save,
  change_master, and the generator. Keeping it pure makes it fully unit-testable.
- `app.rs` owns UI state and never stores the master password after derivation.

## What is left to the builder

- Final crate versions and exact function signatures.
- Clipboard clearing mechanism (`arboard` thread vs. egui clipboard); prefer
  `arboard` for reliable clearing.
- Final egui layout/styling details.
- Whether the vault path can be overridden by an environment variable for
  testing (useful for integration tests).
