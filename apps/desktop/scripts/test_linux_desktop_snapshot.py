#!/usr/bin/env python3
"""Exercise the extracted Tauri/WebKit UI on a private Xvfb and D-Bus session."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import tempfile
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib

from test_linux_desktop_window import TITLE, verify_window, visible_windows


DATA_FIELD = "Dossier de données ARETOVUS (testnet uniquement)"
CONNECT = "Connecter le nœud"
MISSING = "Dossier introuvable ou inaccessible"
VALIDATED = "Snapshot local validé"
HASH_FIELD = "Hash du bloc"
SEARCH_HASH = "Chercher par hash"
SEARCHED = "Recherché"
INPUT_ROLES = {Atspi.Role.ENTRY, Atspi.Role.TEXT}


def start_accessibility_bus() -> str:
    if not os.environ.get("DBUS_SESSION_BUS_ADDRESS", "").startswith("unix:"):
        raise RuntimeError("Run the smoke test inside a private local D-Bus session")
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    bus.call_sync(
        "org.a11y.Bus", "/org/a11y/bus", "org.freedesktop.DBus.Properties", "Set",
        GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True))),
        None, Gio.DBusCallFlags.NONE, 5_000,
    )
    (address,) = bus.call_sync(
        "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus", "GetAddress", None,
        GLib.VariantType.new("(s)"), Gio.DBusCallFlags.NONE, 5_000,
    ).unpack()
    if not address.startswith("unix:"):
        raise RuntimeError("Expected a local accessibility bus")
    return address


def descendants(root, deadline):
    pending = [root]
    visited = 0
    while pending:
        if time.monotonic() >= deadline:
            return
        element = pending.pop()
        visited += 1
        if visited > 512:
            raise RuntimeError("The accessibility tree exceeded the lab node limit")
        yield element
        count = element.get_child_count()
        if count > 512:
            raise RuntimeError("The accessibility tree exceeded the lab child limit")
        for index in reversed(range(count)):
            if time.monotonic() >= deadline:
                return
            child = element.get_child_at_index(index)
            if child is not None:
                pending.append(child)


def web_document(pid, deadline):
    desktop = Atspi.get_desktop(0)
    if desktop is None:
        return None
    for index in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(index)
        if app is None or app.get_process_id() != pid:
            continue
        app.clear_cache()
        for element in descendants(app, deadline):
            if element.get_role() == Atspi.Role.FRAME and element.get_name() == TITLE:
                return next((child for child in descendants(element, deadline)
                             if child.get_role() == Atspi.Role.DOCUMENT_WEB), None)
    return None


def accessible_text(element):
    text = element.get_text_iface()
    if text is not None:
        # GI can return an Accessible implementing Text. Dispatch explicitly to
        # the interface: Accessible.get_text() is a different, zero-arg method.
        length = Atspi.Text.get_character_count(text)
        if 0 < length <= 1024:
            return Atspi.Text.get_text(text, 0, length)
    return None


def labels(element):
    name = element.get_name()
    if name:
        yield name
    value = accessible_text(element)
    if value:
        yield value


class Desktop:
    def __init__(self, process, window, environment):
        self.process = process
        self.window = window
        self.environment = environment

    def wait(self, description, query, *, seconds=25):
        deadline = time.monotonic() + seconds
        last_error = None
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RuntimeError(f"Desktop exited while waiting for {description}")
            try:
                document = web_document(self.process.pid, deadline)
                if document is not None:
                    result = query(document, deadline)
                    if result and self.process.poll() is None:
                        return result
            except GLib.Error as error:
                last_error = error
            time.sleep(0.2)
        raise TimeoutError(f"Timed out waiting for {description}") from last_error

    def control(self, name, roles, required_state, *, value=None):
        def find(root, deadline):
            for element in descendants(root, deadline):
                if (element.get_role() in roles and element.get_name() == name
                        and element.get_state_set().contains(required_state)
                        and (value is None or accessible_text(element) == value)):
                    return element
            return None

        description = name if value is None else f"{name} to contain the exact typed value"
        return self.wait(description, find)

    def xdotool(self, *arguments):
        return subprocess.run(
            ["/usr/bin/xdotool", *arguments], env=self.environment, check=True,
            capture_output=True, text=True, timeout=5,
        ).stdout.strip()

    def type_text(self, name, value):
        field = self.control(name, INPUT_ROLES, Atspi.StateType.EDITABLE)
        self.xdotool("windowfocus", "--sync", self.window)
        component = field.get_component_iface()
        if component is None or not component.grab_focus():
            raise RuntimeError(f"Could not focus {name}")
        self.control(name, INPUT_ROLES, Atspi.StateType.FOCUSED)
        if self.xdotool("getwindowfocus") != self.window:
            raise RuntimeError("The verified ARETOVUS window lost keyboard focus")
        self.xdotool("key", "--clearmodifiers", "ctrl+a", "BackSpace")
        self.xdotool("type", "--clearmodifiers", "--", value)
        self.control(name, INPUT_ROLES, Atspi.StateType.FOCUSED, value=value)

    def submit(self, button_name):
        self.control(button_name, {Atspi.Role.PUSH_BUTTON}, Atspi.StateType.SENSITIVE)
        if self.xdotool("getwindowfocus") != self.window:
            raise RuntimeError("The verified ARETOVUS window lost keyboard focus before submit")
        # Use the focused form's real keyboard submit event. An accepted
        # accessibility action does not confirm that its click reached React.
        self.xdotool("key", "--clearmodifiers", "Return")


def read_only_labels(root, deadline):
    for element in descendants(root, deadline):
        if not element.get_state_set().contains(Atspi.StateType.EDITABLE):
            yield from labels(element)


def shows(root, deadline, text):
    return any(text in label for label in read_only_labels(root, deadline))


def is_exact_hash(label, expected_hash):
    # WebKit can break long text across lines. Only accept the complete hash
    # within one accessible label, without borrowing text from a sibling.
    return "".join(label.strip().splitlines()) == expected_hash


def shows_hash(root, deadline, expected_hash):
    return any(is_exact_hash(label, expected_hash) for label in read_only_labels(root, deadline))


def shows_search_result(root, deadline, expected_hash):
    for table in descendants(root, deadline):
        if table.get_role() != Atspi.Role.TABLE:
            continue
        for row in descendants(table, deadline):
            if (row.get_role() == Atspi.Role.TABLE_ROW
                    and shows(row, deadline, SEARCHED)
                    and shows_hash(row, deadline, expected_hash)):
                return True
    return False


def snapshot_diagnostics(desktop, expected_hash):
    deadline = time.monotonic() + 3
    document = web_document(desktop.process.pid, deadline)
    if document is None:
        return "WebKit accessibility document unavailable"
    indicators = {
        MISSING: "missing snapshot",
        "Lecture locale en cours": "verification pending",
        "La vérification prend trop de temps": "native timeout",
        "Une lecture est déjà en cours": "bridge busy",
        "La vérification locale ne peut pas démarrer": "bridge unavailable",
        "Le snapshot ne peut pas être validé": "snapshot rejected",
        "Lecture impossible": "invalid bridge response",
        "Nœud indisponible": "node unavailable",
        VALIDATED: "snapshot accepted",
        HASH_FIELD: "explorer hash field",
        SEARCHED: "matched row marker shown",
    }
    observed = set()
    for label in read_only_labels(document, deadline):
        observed.update(outcome for marker, outcome in indicators.items() if marker in label)
        if is_exact_hash(label, expected_hash):
            observed.add("exact native tip shown")
    return ", ".join(sorted(observed)) or "no known snapshot state visible"


def mine_snapshot(package, snapshot, environment):
    snapshot.mkdir()
    subprocess.run(
        [str(package / "aretovus-node"), "testnet", "mine", "--data-dir", str(snapshot),
         "--miner", "11" * 32, "--count", "1"],
        cwd=snapshot.parent, env=environment, capture_output=True, check=True, timeout=100,
    )
    status = subprocess.run(
        [str(package / "aretovus-local-bridge"), "--data-dir", str(snapshot)],
        input=b'{"schema_version":1,"method":"status"}', cwd=snapshot.parent,
        env=environment, capture_output=True, check=True, timeout=30,
    )
    result = json.loads(status.stdout)
    expected_hash = result.get("tip")
    if (type(result.get("height")) is not int or result["height"] != 1
            or not isinstance(expected_hash, str) or not re.fullmatch(r"[a-f0-9]{64}", expected_hash)):
        raise RuntimeError("The disposable native snapshot did not have a valid height-one tip")
    return expected_hash


def exercise_snapshot(package):
    with tempfile.TemporaryDirectory(prefix="aretovus-linux-snapshot-") as temporary:
        work = Path(temporary)
        home = work / "home"
        runtime = work / "runtime"
        home.mkdir(mode=0o700)
        runtime.mkdir(mode=0o700)
        base_environment = {"PATH": os.defpath, "HOME": str(home), "LANG": "C.UTF-8"}
        snapshot = work / "disposable snapshot with spaces"
        expected_hash = mine_snapshot(package, snapshot, base_environment)

        accessibility_address = start_accessibility_bus()
        os.environ["AT_SPI_BUS_ADDRESS"] = accessibility_address
        Atspi.set_timeout(1_000, 3_000)
        if Atspi.init() not in (0, 1):
            raise RuntimeError("Could not initialize AT-SPI")
        environment = {
            **base_environment,
            "DISPLAY": os.environ["DISPLAY"], "XAUTHORITY": os.environ["XAUTHORITY"],
            "DBUS_SESSION_BUS_ADDRESS": os.environ["DBUS_SESSION_BUS_ADDRESS"],
            "AT_SPI_BUS_ADDRESS": accessibility_address, "XDG_RUNTIME_DIR": str(runtime),
            "GDK_BACKEND": "x11",
        }
        with tempfile.TemporaryFile() as diagnostic:
            process = subprocess.Popen(
                [str(package / "aretovus-desktop")], cwd=home, env=environment,
                stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=diagnostic,
                start_new_session=True,
            )
            desktop = None
            try:
                verify_window(process)
                windows = visible_windows(process.pid)
                if len(windows) != 1:
                    raise RuntimeError("Expected one visible window from the extracted desktop process")
                desktop = Desktop(process, windows.pop(), environment)
                desktop.type_text(DATA_FIELD, str(work / "missing snapshot"))
                desktop.submit(CONNECT)
                desktop.wait("native rejection of a missing path", lambda root, deadline: shows(root, deadline, MISSING))
                print("Verified the desktop rejected a missing directory", flush=True)

                desktop.type_text(DATA_FIELD, str(snapshot))
                desktop.submit(CONNECT)
                # The verified tip and the editable explorer form depend on
                # a successful native response. WebKit's accessibility tree
                # can expose both without returning the live announcement.
                desktop.wait("exact native tip in the read-only dashboard",
                             lambda root, deadline: shows_hash(root, deadline, expected_hash),
                             seconds=40)
                desktop.control(HASH_FIELD, INPUT_ROLES, Atspi.StateType.EDITABLE)
                print("Verified the desktop displayed the exact native tip and enabled search", flush=True)

                desktop.type_text(HASH_FIELD, expected_hash)
                desktop.submit(SEARCH_HASH)
                desktop.wait("exact native hash in the marked search-result row",
                             lambda root, deadline: shows_search_result(root, deadline, expected_hash),
                             seconds=40)
                if not visible_windows(process.pid):
                    raise RuntimeError("The extracted desktop window disappeared during the UI exercise")
                print("Verified WebKit rejected a missing directory, displayed the native tip and found its block by hash")
            except Exception as error:
                diagnostic.seek(max(0, diagnostic.seek(0, os.SEEK_END) - 4096))
                detail = diagnostic.read(4096).decode("utf-8", errors="replace").strip()
                state = "desktop window unavailable"
                if desktop is not None:
                    try:
                        state = snapshot_diagnostics(desktop, expected_hash)
                    except (GLib.Error, RuntimeError):
                        state = "snapshot diagnostics unavailable"
                raise RuntimeError(f"{error}; UI state: {state}; desktop stderr tail: {detail}") from error
            finally:
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                process.wait(timeout=5)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path, help="directory of the verified extracted Linux lab")
    args = parser.parse_args()
    exercise_snapshot(args.package.resolve(strict=True))
