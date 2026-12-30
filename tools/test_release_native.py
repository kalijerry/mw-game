"""离线验收发版入口，工具替身只写临时目录。"""

import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import unittest
import zipfile


RELEASE = Path(__file__).parent / "release"
CARGO = r"""
set -eu
echo "${PWD##*/} ${RUSTFLAGS:-none} $*" >> "$CALLS"
[[ "$1" == build ]] || exit 0
case "${PWD##*/}" in
    client)
        name=mw-game; dst=target
        [[ "$*" != *mw-inspector* ]] || name=mw-inspector
        [[ "$*" != *mw-agent* ]] || name=mw-agent
        ;;
    network) name=mw-network; dst=target ;;
    *)
        dst=network/target
        name=mw-mcp
        [[ "$*" != *mw-relayd* ]] || name=mw-relayd
        ;;
esac
if [[ "$RUNNER_OS" == Windows ]]; then name+=.exe; fi
if [[ "${MW_WIN_CROSS:-}" == 1 ]]; then dst+=/x86_64-pc-windows-gnu; name+=.exe; fi
mkdir -p "$dst/release"
cp "$FAKE" "$dst/release/$name"
"""
BIN = r"""
set -eu
[[ "$1" == --smoke ]]
mkdir -p "$MW_SAVE_DIR/logs"
echo OK > "$MW_SAVE_DIR/logs/game.log"
if [[ "${CRASH:-}" ]]; then
    mkdir -p "$MW_SAVE_DIR/crashes"
    touch "$MW_SAVE_DIR/crashes/file"
fi
"""


@unittest.skipUnless(os.name == "posix", "需要 bash")
class NativeRelease(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = root = Path(temp.name)
        (root / "tools/release").mkdir(parents=True)
        for script in ["native.sh", "symbols.sh", "smoke.sh", "assemble.sh", "prune_deps.sh", "package.sh",
                       "windows_upscale.sh", "server_package.sh", "开服说明.txt", "zip_dir.py"]:
            shutil.copy(RELEASE / script, root / "tools/release")
        for directory in ["client", "network", "bin"]:
            (root / directory).mkdir()
        self.script("tools/verify_server.sh", 'test -x "$1"')
        self.script("bin/program", BIN)
        self.script("bin/cargo", CARGO)
        self.env = dict(os.environ, PATH=f"{root}/bin:{os.environ['PATH']}",
                        FAKE=str(root / "bin/program"), RUNNER_OS="Linux",
                        CALLS=str(root / "commands"), MW_OUTPUT=str(root / "env"),
                        PGO_CLIENT="client.data", PGO_SERVER="server.data")
        self.env.pop("RUSTFLAGS", None)

    def script(self, filename, body):
        file = self.root / filename
        file.write_text("#!/usr/bin/env bash\n" + body + "\n")
        file.chmod(0o755)

    def execute(self, script, *args, expect=0):
        result = subprocess.run(["bash", f"tools/release/{script}.sh", *args],
                                cwd=self.root, env=self.env, capture_output=True, text=True)
        self.assertEqual(result.returncode, expect, result.stderr)

    def package_files(self):
        for f in ["assets/fonts/font", "assets/packs/default/index", "assets/packs/modern/pack.json",
                  "assets/packs/relief/pack.json", "docs/guides/devtools.md", "README.txt", "THIRD_PARTY_LICENSES.txt"]:
            (self.root / f).parent.mkdir(parents=True, exist_ok=True)
            (self.root / f).write_text("fixture")

    def assert_client_packs(self, names, folder):
        prefix = f"{folder}/assets/packs/"
        packs = {name[len(prefix):].split("/")[0] for name in names
                 if name.startswith(prefix) and name != prefix}
        self.assertEqual(packs, {"default", "modern"})

    def test_existing_packs_do_not_leak_into_a_new_archive(self):
        self.package_files()
        old = self.root / "bundle/assets/packs/relief/pack.json"
        old.parent.mkdir(parents=True)
        old.write_text("old")
        self.env.update(EXE="bin/program", SRV="bin/program", MCP="bin/program")
        self.execute("package", "bundle", "README.txt", "test", expect=1)
        self.assertEqual(old.read_text(), "old")
        self.assertFalse((self.root / "bundle.tar.gz").exists())

    def test_isolation_and_linux_archive(self):
        for step in ["test", "client", "inspector", "agent", "server", "mcp", "relay"]:
            self.execute("native", step)
        calls = (self.root / "commands").read_text()
        self.assertIn("fmt --all -- --check", calls)
        self.assertIn("clippy --workspace --all-targets --locked -- -D warnings", calls)
        self.assertIn("test --workspace --locked --release", calls)
        self.assertIn("client -Cprofile-use=client.data build --release --locked", calls)
        self.assertIn("network -Cprofile-use=server.data build --release --locked", calls)
        self.assertIn("none build --release --locked -p mw-mcp --target-dir network/target", calls)
        self.assertIn("none build --release --locked -p mw-relayd --target-dir network/target", calls)
        self.env.update(x.split("=", 1) for x in (self.root / "env").read_text().splitlines())
        self.package_files()
        self.execute("package", "bundle", "README.txt", "build test")
        with tarfile.open(self.root / "bundle.tar.gz") as archive:
            for name in ["mw-game", "mw-network", "mw-mcp", "mw-relayd", "mw-inspector", "mw-agent"]:
                self.assertTrue(archive.getmember(f"bundle/{name}").mode & 0o111)
            self.assertEqual(archive.extractfile("bundle/BUILD.txt").read(), b"build test\n")
            self.assert_client_packs(archive.getnames(), "bundle")
            for name in ["assets/fonts/font", "assets/packs/default/index", "assets/packs/modern/pack.json",
                         "README.txt", "开发者工具说明.md", "第三方许可证.txt"]:
                self.assertIn(f"bundle/{name}", archive.getnames())
        with tarfile.open(self.root / "mw-server-bundle.tar.gz") as archive:
            for name in ["mw-server", "mw-relayd"]:
                self.assertTrue(archive.getmember(f"mw-server-bundle/{name}").mode & 0o111)
            for name in ["开服说明.txt", "第三方许可证.txt", "BUILD.txt"]:
                self.assertIn(f"mw-server-bundle/{name}", archive.getnames())

    def test_recording_ships_only_with_rolling_builds(self):
        self.env["PGO_CLIENT"] = ""
        self.execute("native", "client")
        self.env["MW_TRACE"] = "1"
        self.execute("native", "client")
        formal, rolling = (self.root / "commands").read_text().splitlines()
        self.assertTrue(rolling.endswith("-p mw-desktop --features trace"))
        self.assertTrue(formal.endswith("-p mw-desktop"))

    def test_symbols_are_split_from_the_shipped_binary(self):
        self.env["MW_SYMBOLS"] = str(self.root / "symbols")
        self.script("bin/objcopy", 'if [[ "$1" == --only-keep-debug ]]; then cp "$2" "$3"; else echo stripped >> "$2"; fi')
        self.execute("native", "server")
        self.assertTrue((self.root / "symbols/mw-network.debug").is_file())
        self.assertNotIn("stripped", (self.root / "symbols/mw-network.debug").read_text().splitlines())
        self.assertIn("stripped", (self.root / "network/target/release/mw-network").read_text().splitlines())

    def test_crash_aborts_before_exporting_executable(self):
        self.env["CRASH"] = "1"
        self.execute("native", "client", expect=1)
        self.assertFalse((self.root / "env").exists())

    def test_macos_single_arch_archive(self):
        self.env["RUNNER_OS"] = "macOS"
        for step in ["client", "server", "mcp"]:
            self.execute("native", step)
        self.assertNotIn("--target ", (self.root / "commands").read_text().splitlines()[0])
        self.env.update(x.split("=", 1) for x in (self.root / "env").read_text().splitlines())
        self.package_files()
        self.execute("package", "bundle", "README.txt", "build test")
        # 这一步在发版时跑在 Linux 上，执行位要在压缩包里保住。
        for name, programs in [("bundle", ["mw-game", "mw-network", "mw-mcp"]),
                               ("mw-server-bundle", ["mw-server"])]:
            with zipfile.ZipFile(self.root / f"{name}.zip") as archive:
                for program in programs:
                    self.assertTrue(archive.getinfo(f"{name}/{program}").external_attr >> 16 & 0o111)
                self.assertIn(f"{name}/第三方许可证.txt", archive.namelist())
                if name == "bundle":
                    self.assert_client_packs(archive.namelist(), name)

    def test_assemble_requires_each_binary_once(self):
        for job, names in [("client", ["mw-game"]), ("server", ["mw-network", "mw-mcp", "mw-relayd"]),
                           ("inspector", ["mw-inspector"])]:
            (self.root / "parts" / job).mkdir(parents=True)
            for name in names:
                (self.root / "parts" / job / name).write_text("x")
        self.execute("assemble", "parts")
        self.assertEqual((self.root / "env").read_text().splitlines(), [
            "EXE=parts/client/mw-game", "SRV=parts/server/mw-network",
            "MCP=parts/server/mw-mcp", "INSPECTOR=parts/inspector/mw-inspector",
            "RELAY=parts/server/mw-relayd"])
        (self.root / "parts/server/mw-mcp").unlink()
        self.execute("assemble", "parts", expect=1)

    def test_prune_keeps_external_only(self):
        release = self.root / "target/aarch64-apple-darwin/release"
        for f in ["deps/libserde-1.rlib", "deps/libmw_world-1.rlib", "deps/mw_game-2",
                  ".fingerprint/mw-world-1/x", ".fingerprint/serde-1/x", "mw-game"]:
            (release / f).parent.mkdir(parents=True, exist_ok=True)
            (release / f).write_text("x")
        self.execute("prune_deps", "target", "missing")
        left = sorted(str(p.relative_to(release)) for p in release.rglob("*") if p.is_file())
        self.assertEqual(left, [".fingerprint/serde-1/x", "deps/libserde-1.rlib"])

    def test_windows_cross_skips_running_and_rejects_extra_libraries(self):
        self.env.update(MW_WIN_CROSS="1", CRASH="1")
        self.script("bin/x86_64-w64-mingw32-objdump", 'echo "DLL Name: ${DLL:-kernel32.dll}"')
        self.execute("native", "client")
        self.assertEqual((self.root / "env").read_text(),
                         "EXE=client/target/x86_64-pc-windows-gnu/release/mw-game.exe\n")
        self.env["DLL"] = "libstdc++-6.dll"
        self.execute("native", "client", expect=1)

    def test_executable_suffix(self):
        self.env["RUNNER_OS"] = "Windows"
        for step in ["client", "server", "mcp", "relay"]:
            self.execute("native", step)
        self.assertEqual((self.root / "env").read_text().splitlines(), [
            "EXE=client/target/release/mw-game.exe", "SRV=network/target/release/mw-network.exe",
            "MCP=network/target/release/mw-mcp.exe", "RELAY=network/target/release/mw-relayd.exe",
        ])

    def windows_files(self):
        self.package_files()
        self.env.update(RUNNER_OS="Windows", EXE="bin/program", SRV="bin/program", MCP="bin/program")
        self.script("bin/7z", r"""
if [[ "$3" != mw-server-* ]]; then
    [[ "$3" == -mcu=on ]] || exit 1
    shift
fi
python3 -m zipfile -c "$3" "$4"
""")
        self.script("bin/gh", r"""
set -eu
[[ "$1" == api && "$3" == --jq && "$4" == .download_url ]]
[[ "$2" =~ ^repos/intel/xess/contents/(bin/libxess\.dll|LICENSE\.txt|third-party-programs\.txt)\?ref=[0-9a-f]{40}$ ]]
echo "${SITE:-https://artifacts.test}/${BASH_REMATCH[1]}"
""")
        self.script("bin/curl", r"""
set -eu
while [[ "$1" != --output ]]; do shift; done
[[ "$3" == https://artifacts.test/* ]]
name="${3##*/}"
if [[ "${FAIL:-}" == "$name" ]]; then exit 22; fi
printf '%s' "$name" > "$2"
if [[ "${CORRUPT:-}" == "$name" ]]; then echo corrupt >> "$2"; fi
""")
        # 只替换临时副本的期望摘要，仍走真实校验和归档步骤。
        script = self.root / "tools/release/windows_upscale.sh"
        code = script.read_text()
        for prefix, name in [('dll_sha=', 'libxess.dll'), ('fetch LICENSE.txt ', 'LICENSE.txt'),
                             ('fetch third-party-programs.txt ', 'third-party-programs.txt')]:
            digest = hashlib.sha256(name.encode()).hexdigest()
            code, count = re.subn(re.escape(prefix) + r'[a-f0-9]{64}\b', prefix + digest, code)
            self.assertEqual(count, 1)
        script.write_text(code)

    def test_windows_client_ships_runtime_with_both_notices_but_server_does_not(self):
        self.windows_files()
        folder = "mw-nightly-windows-x64"
        self.execute("package", folder, "README.txt", "build test")
        with zipfile.ZipFile(self.root / f"{folder}.zip") as z:
            for path in ["libxess.dll", "licenses/XeSS/LICENSE.txt", "licenses/XeSS/third-party-programs.txt"]:
                self.assertEqual(z.read(f"{folder}/{path}"), Path(path).name.encode())
            self.assert_client_packs(z.namelist(), folder)
            self.assertNotIn(f"{folder}/mw_nss.dll", z.namelist())
            self.assertIn(b"licenses/XeSS/", z.read(f"{folder}/第三方许可证.txt"))
            self.assertIn(hashlib.sha256(b"libxess.dll").hexdigest().encode(), z.read(f"{folder}/BUILD.txt"))
        with zipfile.ZipFile(self.root / "mw-server-windows-x64.zip") as z:
            self.assertFalse(any("xess" in name.lower() or name.endswith(".dll") for name in z.namelist()))

    def test_runtime_and_notices_are_mandatory(self):
        self.windows_files()
        for i, name in enumerate(["libxess.dll", "LICENSE.txt", "third-party-programs.txt"]):
            for failure, status in [("FAIL", 22), ("CORRUPT", 1)]:
                with self.subTest(name=name, failure=failure):
                    folder = f"bundle-{failure}-{i}"
                    self.env[failure] = name
                    self.execute("package", folder, "README.txt", "build test", expect=status)
                    del self.env[failure]
                    self.assertFalse((self.root / folder / "libxess.dll").exists())
                    self.assertFalse((self.root / f"{folder}.zip").exists())
                    self.assertFalse((self.root / "env").exists())

    def test_windows_refuses_stale_files(self):
        self.windows_files()
        (self.root / "bundle").mkdir()
        (self.root / "old.zip").write_bytes(b"old")
        for name in ["bundle", "old"]:
            self.execute("package", name, "README.txt", "test", expect=1)
        self.assertEqual((self.root / "old.zip").read_bytes(), b"old")
        self.assertFalse((self.root / "env").exists())

    def test_windows_requires_https(self):
        self.windows_files()
        self.env["SITE"] = "http://artifacts.test"
        self.script("bin/curl", "exit 91")
        self.execute("package", "insecure", "README.txt", "test", expect=1)
        self.assertFalse((self.root / "env").exists())
