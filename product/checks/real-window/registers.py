"""Print, as JSON text, the decomposition registers the coverage report reads; read, never run."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
REGISTERS = {
    "ledger": "execution/_Decomposition/ScopeLedger.csv",
    "deliverables": "execution/_Decomposition/Deliverables.csv",
}


def main():
    print(json.dumps({key: (ROOT / path).read_text(encoding="utf-8") for key, path in REGISTERS.items()}))


if __name__ == "__main__":
    main()
