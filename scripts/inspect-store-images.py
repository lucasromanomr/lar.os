#!/usr/bin/env python3
"""Refresh the offline image evidence. Only a real test can add test dates."""

import hashlib
import json
import subprocess
from datetime import datetime, timezone
from pathlib import Path

import yaml

STORE = Path(__file__).resolve().parents[1] / "crates/infrastructure/src/store"
EVIDENCE = STORE / "selection-evidence.json"


def digest(data):
    return "sha256:" + hashlib.sha256(data).hexdigest()


def manifest(name):
    raw = subprocess.check_output(
        ["docker", "buildx", "imagetools", "inspect", "--raw", name], timeout=40
    )
    return digest(raw), json.loads(raw)


def inspect(name, recipe, old):
    compose = recipe["compose"]
    services = yaml.safe_load(compose)["services"]
    if list(services) != [name]:
        raise ValueError(f"{name} needs an explicit multi-service review")
    image = services[name]["image"]
    index, data = manifest(image)
    if "@" in image and image.split("@")[1] != index:
        raise ValueError(f"{name} has a different pinned image")
    record = {
        "image": image,
        "index": index,
        "version": recipe["version"],
        "port": recipe["port"],
        "recipe": digest(compose.encode()),
    }
    same = all(old.get(k) == v for k, v in record.items())
    record["checked"] = datetime.now(timezone.utc).date().isoformat()
    record["platforms"] = {}
    repository = image.split("@")[0].split(":")[0]
    for arch in ("amd64", "arm64"):
        match = next(
            item for item in data["manifests"]
            if item["platform"]["os"] == "linux" and item["platform"]["architecture"] == arch
        )
        actual, child = manifest(repository + "@" + match["digest"])
        if actual != match["digest"]:
            raise ValueError(f"{name} {arch} manifest digest mismatch")
        prior = old["platforms"].get(arch, {}) if same else {}
        if prior.get("manifest") != actual:
            prior = {}
        record["platforms"][arch] = {
            "manifest": actual,
            "config": child["config"]["digest"],
            "layers": {layer["digest"]: layer["size"] for layer in child["layers"]},
            "installed": prior.get("installed"),
            "restored": prior.get("restored"),
        }
    print(f"{name}  {index}", flush=True)
    return record


def main():
    recipes = yaml.safe_load((STORE / "selection.yaml").read_text())
    old = json.loads(EVIDENCE.read_text()) if EVIDENCE.exists() else {}
    records = {name: inspect(name, recipe, old.get(name, {})) for name, recipe in recipes.items()}
    EVIDENCE.write_text(json.dumps(records, indent=2) + "\n")


if __name__ == "__main__":
    main()
