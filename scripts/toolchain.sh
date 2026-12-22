# Source from the launch scripts. Some sandboxed Linux installs have a broken
# cargo/rustc wrapper but a working stable toolchain already installed by rustup.
if ! (cargo --version && rustc --version) >/dev/null 2>&1; then
    for stable in "${RUSTUP_HOME:-$HOME/.rustup}"/toolchains/stable-*/bin; do
        if [[ -x "$stable/cargo" && -x "$stable/rustc" ]]; then
            export PATH="$stable:$PATH"
            break
        fi
    done
fi
