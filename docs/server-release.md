# Server releases

Prebuilt Linux and Windows builds of `quill-server` are attached to the GitHub releases of
[quillmc/quillmc](https://github.com/quillmc/quillmc/releases).

## Assets

| Asset | Linking | Minimum |
| --- | --- | --- |
| `quill-server-linux-x86_64-glibc228` | dynamic glibc | glibc 2.28 |
| `quill-server-linux-x86_64-musl` | static musl | any x86-64 Linux supported by the Rust musl target |
| `quill-server-windows-x86_64.exe` | static MSVC CRT | Windows 10/11 x64 |
| `*.sha256` | SHA-256 checksum | |

Use the glibc build on a glibc distribution. It links only against the C library, `libm` and
`libgcc`; it does not link audio or controller libraries. Use the musl build on a musl
distribution such as Alpine, or when no glibc version is new enough.

The glibc 2.28 floor covers Debian 10 and newer, Ubuntu 20.04 and newer, and
RHEL/Alma/Rocky 8 and newer. Ubuntu 18.04 (glibc 2.27) and older use the musl build.

## Run

```sh
chmod +x quill-server-linux-x86_64-glibc228
./quill-server-linux-x86_64-glibc228
```

On first launch the server bootstraps the required protocol and game data into `./resources`
and listens on `0.0.0.0:25565`. Use `--port` to change the port and `--world` for the world
folder. On a musl distribution run `./quill-server-linux-x86_64-musl` instead; on Windows run
`quill-server-windows-x86_64.exe` from a command prompt.

## Verify

```sh
sha256sum -c quill-server-linux-x86_64-glibc228.sha256
```

## How the binaries are built

[`.github/workflows/server-release.yml`](../.github/workflows/server-release.yml) builds the two
assets in parallel on GitHub-hosted Ubuntu runners, inside containers with the glibc each build
should support:

- **glibc 2.28:** `debian:10` (glibc 2.28), Rust 1.101.0 from `rustup`, and
  `cargo build --release --locked -p horizon-client --bin quill-server --no-default-features`.
- **musl:** `ubuntu:24.04` with `musl-tools`, the same command with
  `--target x86_64-unknown-linux-musl`, `musl-gcc` as the linker and `+crt-static`.
- **Windows x64:** `windows-latest`, Rust 1.101.0, and
  `RUSTFLAGS="-C target-feature=+crt-static"` with the same build command.

The workflow fails if the glibc binary needs a symbol newer than `GLIBC_2.28`, links
`libasound` or `libudev`, the musl binary is not statically linked, or the Windows binary is not
x64 or imports a DLL Windows does not ship. The release is updated
when a `v*` tag is pushed, or by running the workflow by hand with a tag to build:

```sh
gh workflow run server-release.yml -f tag=v0.1.0
```

## Reproduce locally

The glibc build needs the Debian 10 container and a current CA bundle for `rustup` and
`cargo`:

```sh
docker run --rm -v "$PWD:/src" -w /src \
  -v /etc/ssl/certs/ca-certificates.crt:/host-ca.pem:ro \
  -e SSL_CERT_FILE=/host-ca.pem -e CURL_CA_BUNDLE=/host-ca.pem \
  debian:10 bash -euxc '
    printf "deb http://archive.debian.org/debian buster main\ndeb http://archive.debian.org/debian buster-updates main\ndeb http://archive.debian.org/debian-security buster/updates main\n" > /etc/apt/sources.list
    apt-get -o Acquire::Check-Valid-Until=false update
    apt-get install -y --no-install-recommends build-essential cmake curl pkg-config
    curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.101.0
    . /root/.cargo/env
    cargo build --release --locked -p horizon-client --bin quill-server --no-default-features
  '
```

Building on a newer host glibc produces a binary that requires that newer glibc; do not use
the host toolchain for release builds.

## Notes

- The Linux assets are 64-bit x86-64 binaries; the Windows asset is a 64-bit x86-64 PE executable.
- The server build uses `--no-default-features`: no audio, controller or Horizon extras.
- QuillMC is not an official Minecraft product and is not approved by or associated with
  Mojang or Microsoft.
