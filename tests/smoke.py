"""Exercise the release binary against a temporary Hyprland IPC server."""
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time

binary = Path(__file__).resolve().parents[1] / "target/release/sonicdesk"


def cli(*args, ok=True):
    result = subprocess.run([binary, *args], env=env, timeout=4, capture_output=True, text=True)
    assert (result.returncode == 0) == ok, (args, result)
    return result.stdout


def listen(instance):
    path = root / "hypr" / instance / ".socket2.sock"
    path.parent.mkdir(parents=True)
    server = socket.socket(socket.AF_UNIX)
    server.bind(str(path))
    server.listen()
    server.settimeout(6)
    return server


with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    env = dict(os.environ, XDG_CONFIG_HOME=directory, XDG_RUNTIME_DIR=directory,
               HYPRLAND_INSTANCE_SIGNATURE="mock", SDL_AUDIO_DRIVER="dummy")
    config = root / "sonicdesk/config.toml"
    config.parent.mkdir()
    config.write_text("[events.window_opened]\ncooldown_ms=5000\n")
    with listen("mock") as server, subprocess.Popen([binary, "start"], env=env) as daemon:
        try:
            with server.accept()[0] as stream:
                cli("start", ok=False)
                assert "audio=standby" in cli("status")
                cli("test", "window_closed")
                assert "audio=ready" in cli("status")
                stream.sendall(b"openwindow>>a,1,app,title\n" * 100)
                time.sleep(.1)
                cli("test", "window_opened", ok=False)
                cli("mute")
                assert "enabled=false" in cli("status")
                cli("toggle")
                cli("volume", "40")
                config.write_text("[audio]\nmax_voices=-1")
                cli("reload", ok=False)
                assert "40%" in cli("status")
                report = cli("report")
                assert "Configuration rejected" in report
                assert all(value not in report for value in ("title", "app,", directory, "window_opened"))
                with listen("next") as replacement:
                    server.close()  # Leave a stale socket as a crashed compositor would.
                    stream.close()
                    with replacement.accept()[0]:
                        assert "hyprland=true" in cli("status")
                        cli("stop")
                        assert daemon.wait(timeout=3) == 0
        finally:
            if daemon.poll() is None:
                daemon.kill()
    assert not (root / "sonicdesk.sock").exists()
