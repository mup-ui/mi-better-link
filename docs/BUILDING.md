# Building

## PC server (Windows 10/11, macOS)

Prereqs: [Rust](https://rustup.rs) 1.75+.

```bash
cd pc-server
cargo build --release
# binary: target/release/mibl-server  (serves dashboard on http://localhost:9420)
```

Run checks locally:

```bash
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo check --workspace
```

macOS notes: no extra deps for the skeleton; VideoToolbox backend (v0.4) will use
`metal` + `screencapturekit` crates.

Windows notes: NVENC backend (v0.2) links against the CUDA video SDK headers;
the skeleton itself is dependency-free and builds on any OS for CI.

## Android client (Quest 2/3/3S)

Prereqs: Android Studio (or command-line tools) with SDK 34, JDK 17.

```bash
cd android-client
./gradlew assembleRelease   # app/build/outputs/apk/release/app-release.apk
adb install app/build/outputs/apk/release/app-release.apk
```

On the headset allow "Install unknown apps" for your file manager / adb.

## Dashboard

Single self-contained file: `pc-server/dashboard/index.html`. No build step.
Open it directly to iterate on the UI with mock data (`?mock=1`).
