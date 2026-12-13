"""Run an isolated Linux echo-provider soak test with a real Muse binary and bwrap."""
import concurrent.futures
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from urllib.error import HTTPError


def run(server, muse, root):
    workspace = root / "lane"
    workspace.mkdir()
    wrapper = root / "worker"
    wrapper.write_text("""#!/bin/sh
exec bwrap --die-with-parent --unshare-pid --unshare-ipc --cap-drop ALL --clearenv \\
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 \\
  --ro-bind /etc /etc --dev /dev --proc /proc --tmpfs /tmp \\
  --ro-bind "$TEST_MUSE" /muse --bind "$PWD" "$PWD" --chdir "$PWD" \\
  --setenv HOME "$PWD" --setenv PATH /usr/bin:/bin --setenv MUSE_NO_AUTO_UPDATE 1 /muse "$@"
""")
    wrapper.chmod(0o700)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    url = f"http://127.0.0.1:{port}/mcp"
    env = dict(PATH=os.environ["PATH"], HOME=str(root), LOCALAPPDATA=str(root),
               TEST_MUSE=str(muse), MYGUI_MUSE_EXEC=str(wrapper), MYGUI_MCT_PORT=str(port),
               MCT_TOKEN_STDIN="1", MYGUI_MCT_MAX_AGENTS="2")
    token = os.urandom(24).hex()
    auth = {"Authorization": f"Bearer {token}"}

    def start():
        proc = subprocess.Popen([server], env=env, cwd=workspace, stdin=subprocess.PIPE)
        proc.stdin.write((token + "\n").encode())
        proc.stdin.close()
        for _ in range(100):
            assert proc.poll() is None
            try:
                with socket.create_connection(("127.0.0.1", port), timeout=1):
                    return proc
            except OSError:
                time.sleep(0.05)
        proc.terminate()
        raise TimeoutError("server did not start")

    def call(name, **args):
        data = json.dumps(dict(jsonrpc="2.0", id=1, method="tools/call",
                               params=dict(name="mct_" + name, arguments=args))).encode()
        req = urllib.request.Request(url, data, {**auth, "Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=60) as response:
            result = json.load(response)["result"]
        assert not result["isError"], result["content"]
        return result["structuredContent"]

    def check_idle():
        for _ in range(100):
            info = call("list_agents", limit=1)
            children = Path(f"/proc/{proc.pid}/task").glob("*/children")
            if not info["active"] and not info["serve_processes"] and not any(
                    f.read_text().strip() for f in children):
                return
            time.sleep(0.1)
        raise AssertionError("remaining hosts after completion")

    proc = start()
    try:
        try:
            urllib.request.urlopen(url, timeout=2).close()
            raise AssertionError("unauthenticated event stream")
        except HTTPError as exc:
            assert exc.code == 401
        team = call("create_team", workspace=str(workspace))["id"]

        def spawn(i):
            result = call("spawn_agent", team_id=team, provider="echo", prompt=f"echo {i}",
                          queue=True, wait=True, no_session_log=True)
            assert result["status"] == "completed", result.get("error")

        with urllib.request.urlopen(urllib.request.Request(url, headers=auth), timeout=10) as stream:
            spawn(0)
            for line in stream:
                if line.startswith(b"data: ") and json.loads(line[6:]).get("status") == "completed":
                    break
            else:
                raise AssertionError("no completion event")
        for batch in range(3):
            with concurrent.futures.ThreadPoolExecutor(4) as pool:
                list(pool.map(spawn, range(4)))
            check_idle()
            print(f"batch {batch+1}: no remaining server children", flush=True)
        rows = call("list_agents", since="2000-01-01T00:00:00Z", fields=["agent_id"])["agents"]
        assert len(rows) == 13 and all(list(row) == ["agent_id"] for row in rows)
        report = call("delegate_orchestration", goal="test", steps=["one", "two"],
                      provider="echo", no_session_log=True)
        assert report["success"] and len(report["workers"]) == 2
        check_idle()
        previous = call("spawn_agent", team_id=team, provider="echo", prompt="first", wait=True)
        assert previous["status"] == "completed"
        proc.terminate()
        assert proc.wait(timeout=20) == 0
        proc = start()
        resumed = call("spawn_agent", team_id=team, resume_agent_id=previous["agent_id"],
                       prompt="continue", wait=True)
        assert resumed["session_id"] == previous["session_id"] and resumed["status"] == "completed"
        check_idle()
        # Delay forwarding completion in the test sandbox. This gives
        # deterministic cancellation, timeout and server-crash windows.
        relay = workspace / "relay.py"
        relay.write_text("""import json, subprocess, sys, time
host = subprocess.Popen(["/muse", *sys.argv[1:]], stdout=subprocess.PIPE)
for line in host.stdout:
    if json.loads(line).get("method") == "turn/completed":
        time.sleep(60)
    sys.stdout.buffer.write(line)
    sys.stdout.buffer.flush()
""")
        wrapper.write_text(wrapper.read_text().replace('1 /muse "$@"', '1 /usr/bin/python3 relay.py "$@"'))
        first = call("spawn_agent", team_id=team, provider="echo", prompt="interrupt")
        second = call("spawn_agent", team_id=team, provider="echo", prompt="stop")
        assert call("list_agents")["active"] == 2
        try:
            call("spawn_agent", team_id=team, provider="echo", prompt="queued",
                 queue=True, queue_timeout_secs=1)
        except AssertionError as error:
            assert "timeout waiting for a free agent slot" in str(error), error
        else:
            raise AssertionError("exceeded capacity")
        stopped = call("stop_agent", agent_id=second["agent_id"])
        assert stopped["status"] == "stopped"
        assert call("list_agents")["active"] == 1
        children = [int(pid) for f in Path(f"/proc/{proc.pid}/task").glob("*/children")
                    for pid in f.read_text().split()]
        assert len(children) == 1, children
        proc.kill()
        proc.wait(timeout=10)
        for _ in range(50):
            stat = Path(f"/proc/{children[0]}/stat")
            try:
                if ") Z " in stat.read_text():
                    break
            except FileNotFoundError:
                break
            time.sleep(0.1)
        else:
            raise AssertionError("host survived server crash")
        wrapper.write_text(wrapper.read_text().replace('1 /usr/bin/python3 relay.py "$@"', '1 /muse "$@"'))
        proc = start()
        recovered = call("spawn_agent", team_id=team, resume_agent_id=first["agent_id"],
                         prompt="continue after crash", wait=True)
        assert recovered["session_id"] == first["session_id"] and recovered["status"] == "completed"
        check_idle()
        print("PASS: queue and timeout, SSE, filters, pipeline, stop, restart and crash recovery")
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=20)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(tmp))
