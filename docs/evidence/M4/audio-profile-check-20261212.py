#!/usr/bin/env python3
"""Read-only red/green check for the missing AMD analog output profile."""

import configparser
import json
import subprocess
from pathlib import Path

CARD_NAME = "alsa_card.pci-0000_09_00.4"
STATE = Path.home() / ".local/state/wireplumber/default-profile"

saved = configparser.ConfigParser()
saved.optionxform = str
saved.read(STATE)
expected = saved["default-profile"][CARD_NAME]

dump = json.loads(subprocess.check_output(["pw-dump"], text=True))
objects = dump if isinstance(dump, list) else [dump]
card = next(
    obj
    for obj in objects
    if obj.get("info", {}).get("props", {}).get("device.name") == CARD_NAME
)
props = card["info"]["props"]
params = card["info"]["params"]
profiles = params["EnumProfile"]
active = params["Profile"][0]["name"]
names = {profile["name"] for profile in profiles}

print(f"card={CARD_NAME}")
print(f"saved_profile={expected}")
print(f"active_profile={active}")
print("available_profiles=" + ",".join(sorted(names)))

analog_profiles = sorted(
    name for name in names if name.startswith("output:analog-stereo")
)
if not analog_profiles:
    print("RED: no analog stereo output profile exists in EnumProfile")
    raise SystemExit(1)
if not active.startswith("output:analog-stereo"):
    print(f"RED: analog profiles exist but none is active: {active}")
    raise SystemExit(1)
print("GREEN: an analog stereo output profile exists and is active")
