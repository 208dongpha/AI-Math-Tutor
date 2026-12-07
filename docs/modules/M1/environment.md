# M1 build environment handoff

The Owner approved keeping mandatory Microsoft C++ Build Tools / Windows SDK shared system components on C while tools, dependency caches and model storage remain on D.

## Paths

```powershell
$env:CARGO_HOME = 'D:\DevTools\Rust\cargo'
$env:RUSTUP_HOME = 'D:\DevTools\Rust\rustup'
$env:NPM_CONFIG_CACHE = 'D:\DevTools\Caches\npm'
$env:TEMP = 'D:\DevTools\Temp'
$env:TMP = 'D:\DevTools\Temp'
$env:PATH = 'D:\DevTools\Rust\cargo\bin;D:\DevTools\Ollama;' + $env:PATH
```

Set these explicitly in build shells: an existing T3 Code process may retain old environment variables until restarted. Cargo build output remains under the repository on D. Do not change the system HOME or USERPROFILE variables.

## Actual setup status

- Rust 1.100.1 and Cargo 1.100.1 execute from D with these homes. Rustfmt and Clippy are installed.
- The Rust homes copied to D were verified file-for-file using SHA-256, including the user's pre-existing Rust directory. Verification marker: `D:\DevTools\Rust\migration-verified.txt`.
- The official Rust uninstaller was invoked with the original C homes to remove only the originals after verification. Cleanup completion must still be checked; do not infer it from the command starting.
- Microsoft C++ Build Tools installation targets `D:\DevTools\VSBuildTools2022`. Installation was still in progress at this handoff; check `vswhere` completion and an actual compilation before reporting it ready. Parent owns the installer; do not run another instance.
- Ollama 0.40.21 is installed at `D:\DevTools\Ollama`. The user setting `OLLAMA_MODELS` points at `D:\DevTools\OllamaModels`, but the running server was still using its original C path when last inspected. Do not pull a model until the running server's storage path is confirmed on D.
- Node/npm were already installed before M1. Do not reinstall them.

No desktop launch, live model generation or M1 quality check is claimed as passed by this environment handoff. Parent handles remaining system setup; Developer continues implementation and runs checks only when prerequisites are ready.
