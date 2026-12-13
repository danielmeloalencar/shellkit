#!/usr/bin/env python3
"""Reproduce the 20-object/320-property decode using only this package."""

import argparse
import json
import sys
from collections import Counter
from pathlib import Path

IMMUTABLE = 0x4
ATOMIC = 0x80000000
PACKAGE_ROOT = Path(__file__).resolve().parents[1]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--request",
        type=Path,
        default=PACKAGE_ROOT / "evidence/restore-request.json",
    )
    parser.add_argument(
        "--properties",
        type=Path,
        default=PACKAGE_ROOT / "evidence/property-metadata.json",
    )
    parser.add_argument("--output", type=Path, help="write the decode here instead of stdout")
    args = parser.parse_args()

    request = json.loads(args.request.read_text())
    metadata = json.loads(args.properties.read_text())["properties"]
    objects = request["objects"]
    counts = request["count_props_per_object"]
    prop_ids = request["props"]
    values = request["values"]

    if len(objects) != len(counts):
        sys.exit("objects/counts length mismatch")
    if sum(counts) != len(prop_ids) or len(prop_ids) != len(values):
        sys.exit("property counts do not match props/values")

    pairs = []
    index = 0
    for obj, count in zip(objects, counts):
        for _ in range(count):
            prop_id = prop_ids[index]
            value = values[index]
            index += 1
            info = metadata.get(str(prop_id))
            if info is None:
                sys.exit(f"missing metadata for property {prop_id}")
            pairs.append((obj, prop_id, info["name"], info["flags"], value))

    immutable = [pair for pair in pairs if pair[3] & IMMUTABLE]
    dpms = [pair for pair in pairs if pair[2] == "DPMS"]
    non_atomic = [pair for pair in pairs if not pair[3] & ATOMIC]
    names = Counter(pair[2] for pair in pairs)

    lines = [
        f"run={request['run']}",
        f"objects={len(objects)} properties={len(pairs)} sum_counts={sum(counts)}",
        f"objects={','.join(map(str, objects))}",
        f"immutable_occurrences={len(immutable)}",
        f"dpms_occurrences={len(dpms)}",
        "unknown_property_ids=0",
        f"non_atomic_bit_occurrences={len(non_atomic)}",
        f"atomic_bit_occurrences={len(pairs) - len(non_atomic)}",
        f"names=Counter({dict(names)})",
        "",
    ]
    lines.extend(
        f"object={obj} property={prop_id} name='{name}' flags={flags:#x} value={value}"
        for obj, prop_id, name, flags, value in pairs
    )
    decoded = "\n".join(lines) + "\n"

    if args.output:
        args.output.write_text(decoded)
    else:
        sys.stdout.write(decoded)
    print(
        f"decoded objects={len(objects)} properties={len(pairs)} "
        f"immutable={len(immutable)} dpms={len(dpms)} non_atomic={len(non_atomic)}",
        file=sys.stderr,
    )


if __name__ == "__main__":
    main()
