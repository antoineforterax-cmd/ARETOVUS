#!/usr/bin/env python3
"""Windows CI: prove the extracted, unsigned ARETOVUS desktop opens a window.

With UI Automation and a disposable wallet, exercise payment lookup and a
loopback reorganization. No assertion about pixels, physical LANs or funds.
"""
from __future__ import annotations

import argparse
from collections.abc import Mapping
import ctypes
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import zipfile

import package_windows_lab as lab
from verify_inclusion import verify as verify_inclusion
from signed_payment_fixture import create_payment, replace_payment_chain

EXPECTED_TITLE = "ARETOVUS — Node Desktop"
WINDOW_TIMEOUT_SECONDS = 45

CI_SECRET_NAMES = (
    "GITHUB_TOKEN", "GH_TOKEN", "ACTIONS_RUNTIME_TOKEN",
    "ACTIONS_ID_TOKEN_REQUEST_TOKEN", "ACTIONS_ID_TOKEN_REQUEST_URL",
)
WEBVIEW_ARGUMENTS = "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"


def sanitized_ci_environment(raw: Mapping[str, str]) -> dict[str, str]:
    """Strip runner credentials and inherited Chromium command-line options."""
    env = dict(raw)
    for name in (*CI_SECRET_NAMES, WEBVIEW_ARGUMENTS):
        env.pop(name, None)
    return env


def gui_ci_environment(baseline: dict[str, str], enable_uia: bool) -> dict[str, str]:
    """Opt into accessibility only while asserting the actual WebView2 UI in CI.

    Chromium normally enables the renderer accessibility tree on demand.
    --force-renderer-accessibility is a diagnostic switch supported by WebView2.
    No extra browser flags or remote debugging listeners are permitted here.
    """
    result = sanitized_ci_environment(baseline)
    if enable_uia:
        result[WEBVIEW_ARGUMENTS] = "--force-renderer-accessibility"
    return result


def binary_digest(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def top_level_windows_for_pid(pid: int) -> list[str]:
    """Enumerate actual visible top-level Win32 windows owned by one PID."""
    if sys.platform != "win32":
        raise RuntimeError("A Windows GUI runner is mandatory for this test")

    from ctypes import wintypes

    user32 = ctypes.WinDLL("user32", use_last_error=True)
    callback_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows.argtypes = (callback_type, wintypes.LPARAM)
    user32.EnumWindows.restype = wintypes.BOOL
    user32.GetWindowThreadProcessId.argtypes = (
        wintypes.HWND, ctypes.POINTER(wintypes.DWORD),
    )
    user32.GetWindowThreadProcessId.restype = wintypes.DWORD
    user32.IsWindowVisible.argtypes = (wintypes.HWND,)
    user32.IsWindowVisible.restype = wintypes.BOOL
    user32.GetWindowTextLengthW.argtypes = (wintypes.HWND,)
    user32.GetWindowTextLengthW.restype = ctypes.c_int
    user32.GetWindowTextW.argtypes = (wintypes.HWND, wintypes.LPWSTR, ctypes.c_int)
    user32.GetWindowTextW.restype = ctypes.c_int
    results: list[str] = []

    @callback_type
    def visit(hwnd, _param):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value != pid or not user32.IsWindowVisible(hwnd):
            return True
        length = user32.GetWindowTextLengthW(hwnd)
        if length <= 0 or length > 2048:
            return True
        title = ctypes.create_unicode_buffer(length + 1)
        if user32.GetWindowTextW(hwnd, title, len(title)):
            results.append(title.value)
        return True

    if not user32.EnumWindows(visit, 0):
        raise RuntimeError("EnumWindows failed; cannot attest visible GUI")
    return results


def wait_for_desktop_window(
    process,
    find_windows,
    *,
    timeout: float = WINDOW_TIMEOUT_SECONDS,
    now=time.monotonic,
    sleep=time.sleep,
) -> str:
    """Require one visible matching window owned by the launched GUI PID."""
    deadline = now() + timeout
    while now() < deadline:
        if process.poll() is not None:
            raise RuntimeError("Desktop process exited before a verified window appeared")
        titles = find_windows(process.pid)
        if EXPECTED_TITLE in titles:
            return EXPECTED_TITLE
        sleep(0.25)
    raise TimeoutError("No visible ARETOVUS desktop window before the bounded deadline")


def smoke_archive(archive: Path, uia_script: Path | None = None,
                  wallet: Path | None = None) -> None:
    if sys.platform != "win32":
        raise RuntimeError("Windows only: cannot substitute a Linux simulated GUI")

    lab.verify_archive(archive)
    with tempfile.TemporaryDirectory(prefix="ARETOVUS real desktop window test ") as temp:
        folder = Path(temp) / lab.ROOT.rstrip("/")
        with zipfile.ZipFile(archive) as zipped:
            # verify_archive requires a fixed flat allowlist and checks all
            # members before any extracted file is trusted.
            zipped.extractall(temp)
        expected = set(lab.BINARIES) | {lab.MANIFEST, lab.SUMS, lab.GUIDE}
        if not folder.is_dir() or {item.name for item in folder.iterdir()} != expected:
            raise RuntimeError("Unexpected archive layout after extraction")
        executables = {name: folder / name for name in lab.BINARIES}
        hashes_before = {name: binary_digest(path) for name, path in executables.items()}

        # Keep real testnet miner and PowerShell free of GitHub credentials
        # and browser debugging options; only the extracted CI GUI may enable
        # Chromium accessibility, never a remote DevTools port or production flag.
        environment = sanitized_ci_environment(os.environ)

        # The optional CLI wallet is a build-only test dependency outside the ZIP.
        # Its disposable key and loopback server are gone before WebView starts.
        if wallet is not None and uia_script is None:
            raise ValueError("Signed payment check requires UI Automation")
        disposable_data = None
        if uia_script is not None:
            disposable_data = Path(temp) / "real native testnet snapshot with spaces"
            disposable_data.mkdir()
            if wallet is not None:
                block_hash, tip, txid = create_payment(
                    executables["aretovus-node.exe"], wallet.resolve(strict=True),
                    disposable_data, environment,
                )
                proof_args = [
                    str(executables["aretovus-explorer.exe"]), "--data-dir", str(disposable_data),
                    "--proof", txid,
                ]
                exported = subprocess.run(
                    proof_args, capture_output=True, check=True, timeout=60, env=environment,
                ).stdout
                verify_inclusion(exported, txid, block_hash, 0, 1)
                print("Independent inclusion proof verified against the signed fixture block")
            else:
                mined = subprocess.run(
                    [
                        str(executables["aretovus-node.exe"]), "testnet", "mine",
                        "--data-dir", str(disposable_data),
                        "--miner", "11" * 32, "--count", "1",
                    ],
                    capture_output=True, check=False, timeout=100, env=environment,
                )
                if mined.returncode != 0:
                    raise RuntimeError("Failed to mine disposable testnet snapshot for WebView2 UI smoke")
            verified = subprocess.run(
                [
                    str(executables["aretovus-local-bridge.exe"]),
                    "--data-dir", str(disposable_data),
                ],
                input=b'{"schema_version":1,"method":"status"}',
                capture_output=True, check=True, timeout=30, env=environment,
            )
            status = json.loads(verified.stdout)
            if wallet is None:
                block_hash = tip = status.get("tip")
            if (
                status.get("height") != (3 if wallet else 1)
                or status.get("tip") != tip
                or not isinstance(tip, str)
                or not re.fullmatch(r"[a-f0-9]{64}", tip)
            ):
                raise RuntimeError("Bridge status differs from expected testnet snapshot")

        diagnostic = Path(temp) / "desktop-stderr.log"
        with diagnostic.open("wb") as errors:
            proc = subprocess.Popen(
                [str(executables["aretovus-desktop.exe"])],
                cwd=folder,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=errors,
                env=gui_ci_environment(environment, uia_script is not None),
            )
            try:
                wait_for_desktop_window(proc, top_level_windows_for_pid)
                # The same extracted release GUI process must expose real
                # React/WebView2 controls and reject an invalid folder via IPC.
                if uia_script is not None:
                    if sys.platform != "win32":
                        raise RuntimeError("UI Automation requires Windows")
                    verified_script = uia_script.resolve(strict=True)
                    completed = subprocess.run(
                        [
                            "powershell.exe", "-NoProfile", "-NonInteractive",
                            "-File", str(verified_script),
                            "-TargetPid", str(proc.pid),
                            "-TestDataDir", str(disposable_data),
                            "-TestBlockHash", block_hash,
                            *(["-SignedPayment", "-TestTxid", txid] if wallet else []),
                        ],
                        capture_output=True,
                        check=False,
                        timeout=260,
                        cwd=folder,
                        env=environment,
                    )
                    if completed.returncode != 0:
                        error_text = completed.stderr.decode("utf-8", errors="replace")[-1600:]
                        raise RuntimeError("Actual React/WebView2 UI Automation smoke failed: " + error_text)
                    output = completed.stdout.decode("utf-8", errors="replace")
                    if wallet and "PASS: signed block 2 with 1 transaction and 2 confirmations" not in output:
                        raise RuntimeError("Missing WebView2 proof of the signed payment block")
                    if wallet:
                        if "PASS: recipient history matched signed TXID, amount and fee" not in output:
                            raise RuntimeError("Missing WebView2 address history proof")
                        print("WebView2 recipient history matched signed TXID, amount and fee")
                        if "PASS: WebView2 TXID matched signed payment in block 2 with 2 confirmations" not in output:
                            raise RuntimeError("Missing WebView2 transaction lookup proof")
                        print("WebView2 TXID matched signed payment in block 2 with 2 confirmations")
                        print("WebView2 verified the SPV block at height 2 with 1 transaction and 2 confirmations")
                        replacement = replace_payment_chain(
                            executables["aretovus-node.exe"], executables["aretovus-local-bridge.exe"],
                            disposable_data, environment,
                        )
                        if replacement == tip or proc.poll() is not None:
                            raise RuntimeError("Expected changed tip and original GUI process")
                        revoked = subprocess.run(
                            proof_args, capture_output=True, check=True, timeout=60, env=environment,
                        ).stdout
                        if json.loads(revoked) != {
                            "schema_version": 1, "network": "testnet", "read_only": True,
                            "source": "aretovus-native-explorer", "status": "not_found",
                            "chain_tip": replacement, "chain_height": 4, "txid": txid,
                        }:
                            raise RuntimeError("Proof still available after branch replacement")
                        print("Active-chain proof withdrawn after replacement")
                        recheck = subprocess.run(
                            [*completed.args, "-ReplacementTip", replacement],
                            capture_output=True, timeout=220, cwd=folder, env=environment,
                        )
                        marker = "PASS: same window withdrew confirmations and cleared recipient history after sync"
                        after = recheck.stdout.decode("utf-8", errors="replace")
                        handles = re.findall(r"(?m)^WINDOW_HANDLE=(-?[1-9][0-9]*)\r?$", output)
                        if recheck.returncode or marker not in after.splitlines():
                            details = recheck.stderr.decode("utf-8", errors="replace")[-1200:]
                            raise RuntimeError("Missing Windows reorganization evidence " + details)
                        if len(handles) != 1 or re.findall(r"(?m)^WINDOW_HANDLE=(-?[1-9][0-9]*)\r?$", after) != handles:
                            raise RuntimeError("The original desktop window was replaced")
                        print(marker)
                    if (
                        "PASS: WebView2 React displayed real Rust snapshot" not in output
                        or "PASS: WebView2 hash search located the real mined block" not in output
                    ):
                        raise RuntimeError("UI Automation did not report a real successful interaction")
                    print("Extracted React GUI: invalid-path rejection, real Rust snapshot, explorer and hash lookup verified")
                # A transient startup splash screen is insufficient.
                time.sleep(2)
                if proc.poll() is not None or EXPECTED_TITLE not in top_level_windows_for_pid(proc.pid):
                    raise RuntimeError("The desktop window disappeared after startup")
            except Exception as error:
                snippet = diagnostic.read_bytes()[-1536:].decode("utf-8", errors="replace")
                raise RuntimeError(f"{error}; stderr tail: {snippet}") from error
            finally:
                if proc.poll() is None:
                    proc.terminate()
                try:
                    proc.wait(timeout=12)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5)

        if hashes_before != {name: binary_digest(path) for name, path in executables.items()}:
            raise RuntimeError("The running GUI changed a shipped executable")
        if {item.name for item in folder.iterdir()} != expected:
            raise RuntimeError("The running GUI wrote files into its own installation directory")

    print("PASS: actual extracted ARETOVUS desktop opened a stable visible window on Windows")
    if uia_script is None:
        print("NOT CHECKED: rendered React content, GUI interactions, installer or funds")
    else:
        print("NOT CHECKED: actual pixels, all accessibility modes, live P2P, signed installer or funds")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", required=True, type=Path)
    parser.add_argument("--uia-script", type=Path, default=None)
    parser.add_argument("--wallet", type=Path, help="Test-only CLI wallet, never shipped")
    args = parser.parse_args()
    smoke_archive(args.archive.resolve(strict=True), args.uia_script, args.wallet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
