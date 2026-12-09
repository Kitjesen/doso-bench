"""Pull-mode distributed evaluation worker for Aliyun ECI or on-prem GPU/CPU nodes."""
from __future__ import annotations

import os
import time

import httpx

SERVER_URL = os.getenv("MOTION_BENCH_SERVER", "http://127.0.0.1:8765").rstrip("/")
WORKER_TOKEN = os.getenv("MOTION_BENCH_WORKER_TOKEN", "doso-internal-worker-token")
POLL_INTERVAL_S = float(os.getenv("WORKER_POLL_INTERVAL_S", "3.0"))


def run_worker_loop() -> None:
    print(f"[Worker] Connecting to {SERVER_URL} ...")
    headers = {"X-Worker-Token": WORKER_TOKEN}
    while True:
        try:
            r = httpx.post(f"{SERVER_URL}/api/worker/claim", headers=headers, timeout=15.0)
            if r.status_code == 200:
                job = r.json().get("job")
                if job:
                    print(f"[Worker] Claimed job {job['id']} ({job['track_id']} / {job['name']})")
                    # In production Aliyun ECI / on-prem deployment:
                    # 1. Download package from signed OSS URL
                    # 2. Run deterministic MuJoCo dt=1ms + ONNX single-thread suite
                    # 3. Render top-3 highlight + top-3 failure videos to OSS
                    # 4. POST structured metrics & scenario results back to server
            else:
                print(f"[Worker] Unexpected status {r.status_code}: {r.text}")
        except Exception as exc:
            print(f"[Worker] Poll error: {exc}")
        time.sleep(POLL_INTERVAL_S)


if __name__ == "__main__":
    run_worker_loop()
