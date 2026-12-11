#!/usr/bin/env python3
"""Write a CycloneDX 1.5 SBOM from cargo metadata (stdlib only)."""

import json
import subprocess
import sys

version = sys.argv[1]
output = sys.argv[2]
metadata = json.loads(
    subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked"],
        text=True,
    )
)
components = {}
for package in metadata["packages"]:
    key = (package["name"], package["version"])
    if key in components:
        continue
    component = {
        "type": "library",
        "name": package["name"],
        "version": package["version"],
        "purl": f"pkg:cargo/{package['name']}@{package['version']}",
    }
    license = package.get("license")
    if license:
        component["licenses"] = [{"license": {"id": license}}]
    components[key] = component

document = {
    "bomFormat": "CycloneDX",
    "specVersion": "1.5",
    "version": 1,
    "metadata": {
        "component": {
            "type": "application",
            "name": "aurea-studio",
            "version": version,
            "purl": f"pkg:cargo/aurea-studio@{version}",
        }
    },
    "components": [components[key] for key in sorted(components)],
}
with open(output, "w", encoding="utf-8") as handle:
    json.dump(document, handle, indent=2)
    handle.write("\n")
print(f"wrote {output}")
