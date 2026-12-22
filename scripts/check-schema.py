#!/usr/bin/env python3
"""Check that the published JSON Schema agrees with the conformance fixtures.

Needs the `jsonschema` package (Debian and Ubuntu: python3-jsonschema).
"""

import json
import pathlib
import sys

from jsonschema import Draft202012Validator

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCHEMA = ROOT / "specification" / "schemas" / "document-0.1.schema.json"


def main() -> int:
    schema = json.loads(SCHEMA.read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    validator = Draft202012Validator(schema)
    failures = 0
    documents = sorted((ROOT / "conformance" / "valid").glob("*.json"))
    if not documents:
        print("no conformance documents found", file=sys.stderr)
        return 1
    for path in documents:
        document = json.loads(path.read_text(encoding="utf-8"))
        for error in validator.iter_errors(document):
            failures += 1
            print(f"{path.name}: {error.json_path}: {error.message}", file=sys.stderr)
        # The schema must also refuse unknown members and other versions.
        for change in ({"extra": 1}, {"interactiveui": "9.0"}, {"view": [{"component": 1}]}):
            if validator.is_valid({**document, **change}):
                failures += 1
                print(f"{path.name}: schema accepted {change}", file=sys.stderr)
    print(f"{len(documents)} documents checked, {failures} problems")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
