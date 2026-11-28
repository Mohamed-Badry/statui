#!/bin/sh
set -eu

REPO="Mohamed-Badry/statui"
BINARY_NAME="statui"
INSTALL_DIR="${STATUI_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${STATUI_VERSION:-}"

info() {
    printf '==> %s\n' "$1"
}

warn() {
    printf 'Warning: %s\n' "$1" >&2
}

err() {
    printf 'Error: %s\n' "$1" >&2
    exit 1
}

need_cmd() {
    if ! command -v "$1" >/dev/null 2>&1; then
        err "Required command '$1' not found. Please install it and try again."
    fi
}

detect_target() {
    os="$(uname -s)"
    arch="$(uname -m)"

    case "$os" in
        Linux)
            case "$arch" in
                x86_64 | amd64) echo "x86_64-unknown-linux-musl" ;;
                aarch64 | arm64) echo "aarch64-unknown-linux-gnu" ;;
                armv7l | armv7) echo "armv7-unknown-linux-gnueabihf" ;;
                *) err "Unsupported Linux architecture: $arch" ;;
            esac
            ;;
        Darwin)
            case "$arch" in
                x86_64) echo "x86_64-apple-darwin" ;;
                arm64 | aarch64) echo "aarch64-apple-darwin" ;;
                *) err "Unsupported macOS architecture: $arch" ;;
            esac
            ;;
        *)
            err "Unsupported operating system: $os. See https://github.com/$REPO/releases for pre-built binaries."
            ;;
    esac
}

get_latest_version() {
    tag="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
        | sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' \
        | head -n 1)"

    if [ -z "$tag" ]; then
        err "Failed to determine latest release version from GitHub."
    fi
    echo "$tag"
}

verify_checksum() {
    archive_path="$1"
    archive_name="$2"
    checksums_path="$3"

    expected="$(awk -v f="$archive_name" '$2 == f || $2 == "*" f { print $1; exit }' "$checksums_path")"
    if [ -z "$expected" ]; then
        err "No checksum entry found for $archive_name in checksums.txt."
    fi

    if command -v sha256sum >/dev/null 2>&1; then
        actual="$(sha256sum "$archive_path" | awk '{print $1}')"
    elif command -v shasum >/dev/null 2>&1; then
        actual="$(shasum -a 256 "$archive_path" | awk '{print $1}')"
    else
        warn "Neither sha256sum nor shasum found; skipping checksum verification."
        return 0
    fi

    if [ "$expected" != "$actual" ]; then
        err "Checksum mismatch for $archive_name! Expected $expected, got $actual."
    fi

    info "Checksum verified."
}

main() {
    need_cmd curl
    need_cmd tar

    target="$(detect_target)"

    if [ -z "$VERSION" ]; then
        info "Fetching latest release version..."
        VERSION="$(get_latest_version)"
    fi

    case "$VERSION" in
        v*) ;;
        *) VERSION="v$VERSION" ;;
    esac

    archive_name="${BINARY_NAME}-${VERSION}-${target}.tar.gz"
    base_url="https://github.com/${REPO}/releases/download/${VERSION}"
    archive_url="${base_url}/${archive_name}"
    checksums_url="${base_url}/checksums.txt"

    tmp_dir="$(mktemp -d)"
    trap 'rm -rf "$tmp_dir"' EXIT INT TERM

    archive_path="${tmp_dir}/${archive_name}"
    checksums_path="${tmp_dir}/checksums.txt"

    info "Downloading ${BINARY_NAME} ${VERSION} (${target})..."
    curl -fsSL "$archive_url" -o "$archive_path"

    if curl -fsSL "$checksums_url" -o "$checksums_path" 2>/dev/null; then
        verify_checksum "$archive_path" "$archive_name" "$checksums_path"
    else
        warn "checksums.txt not found for ${VERSION}; skipping checksum verification."
    fi

    info "Extracting archive..."
    tar -xzf "$archive_path" -C "$tmp_dir"

    if [ ! -f "${tmp_dir}/${BINARY_NAME}" ]; then
        err "Expected binary '${BINARY_NAME}' not found inside archive."
    fi

    mkdir -p "$INSTALL_DIR"
    mv "${tmp_dir}/${BINARY_NAME}" "${INSTALL_DIR}/${BINARY_NAME}"
    chmod +x "${INSTALL_DIR}/${BINARY_NAME}"

    info "Installed ${BINARY_NAME} ${VERSION} to ${INSTALL_DIR}/${BINARY_NAME}"

    case ":${PATH}:" in
        *":${INSTALL_DIR}:"*) ;;
        *)
            printf '\nNote: %s is not in your PATH.\n' "$INSTALL_DIR"
            printf 'Add it to your shell profile, e.g.:\n'
            printf '  export PATH="%s:$PATH"\n' "$INSTALL_DIR"
            ;;
    esac
}

main "$@"
