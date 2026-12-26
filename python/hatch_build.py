"""Build one library for one platform. Linux wheel policy tags come from auditwheel."""

import os
import subprocess
from pathlib import Path

from hatchling.builders.hooks.plugin.interface import BuildHookInterface

EMSCRIPTEN = "wasm32-unknown-emscripten"


def target_info(target):
    if target == EMSCRIPTEN:
        # The PyEmscripten wheel tag identifies a specific toolchain ABI.
        version = subprocess.check_output(("emcc", "-dumpversion"), text=True).strip()
        if version != "5.0.3":
            raise ValueError(f"Pyodide 314 requires Emscripten 5.0.3, found {version}")
        return "libcontour_ctypes.so", "pyemscripten_2026_0_wasm32"
    arch, _, system = target.partition("-")
    if arch in ("x86_64", "aarch64"):
        if system == "apple-darwin":
            cpu = "arm64" if arch == "aarch64" else arch
            return "libcontour_ctypes.dylib", f"macosx_11_0_{cpu}"
        if system in ("pc-windows-msvc", "pc-windows-gnullvm"):
            cpu = "arm64" if arch == "aarch64" else "amd64"
            return "contour_ctypes.dll", f"win_{cpu}"
        if system in ("unknown-linux-gnu", "unknown-linux-musl"):
            return "libcontour_ctypes.so", f"linux_{arch}"
    raise ValueError(f"Unsupported Rust target {target!r}")


class ContourBuildHook(BuildHookInterface):
    def initialize(self, version, build_data):
        root = Path(self.root)
        from_sdist = (root / "python/native/Cargo.toml").is_file()
        workspace = root if from_sdist else root.parent

        env = os.environ.copy()
        env["CARGO_PROFILE_RELEASE_LTO"] = "true"
        target = env.get("CARGO_BUILD_TARGET")
        if not target:
            target = subprocess.check_output(
                ("rustc", "--print", "host-tuple"), text=True
            ).strip()
        library, platform = target_info(target)
        # Preserve cross-linker options and avoid embedding checkout paths in panic messages.
        flags = env.get("CARGO_ENCODED_RUSTFLAGS")
        if flags is None:
            options = env.get("RUSTFLAGS", "").split()
        else:
            options = flags.split("\x1f") if flags else []
        cargo_home = Path(env.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
        options.extend(
            (
                f"--remap-path-prefix={workspace}=.",
                f"--remap-path-prefix={cargo_home}=cargo",
            )
        )
        if target.endswith("-darwin"):
            env["MACOSX_DEPLOYMENT_TARGET"] = "11.0"
            options.extend(("-C", f"link-arg=-Wl,-install_name,@rpath/{library}"))
        elif target.endswith("-musl"):
            # The default static CRT prevents Rust from producing a cdylib.
            options.extend(("-C", "target-feature=-crt-static"))
        env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(options)

        native = workspace / "python/native"
        dest = workspace / "target" / "python"
        subprocess.run(
            (
                "cargo",
                "build",
                # The standalone sdist has only two local crates and no registry dependencies.
                "--offline" if from_sdist else "--locked",
                "--release",
                "--manifest-path",
                native / "Cargo.toml",
                "--target",
                target,
                "--target-dir",
                dest,
            ),
            env=env,
            check=True,
        )
        build_data["tag"] = f"py3-none-{platform}"
        build_data["pure_python"] = False
        # Rust emits a Wasm side module. Pyodide loads shared libraries as .so files.
        artifact = "contour_ctypes.wasm" if target == EMSCRIPTEN else library
        path = dest / target / "release" / artifact
        build_data["force_include"][str(path)] = f"bokeh_contour/{library}"
