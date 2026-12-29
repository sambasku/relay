#!/bin/zsh
# Isi relay/.env dari JWT_PUBLIC_KEY milik API.
# Pakai: ./scripts/write-ticket-env.sh ../api/.env
#        ./scripts/write-ticket-env.sh ../docs/env/env_app/staging-sambasku-api.env .env.staging
#        ./scripts/write-ticket-env.sh ../docs/env/env_app/prod-sambasku-api.env .env.production
#        ./scripts/write-ticket-env.sh /path/api/.env /path/relay/.env
set -euo pipefail

api_env=${1:?kasih path file env API}
out=${2:-${0:A:h:h}/.env}

python3 - "$api_env" "$out" <<'PY'
import re, sys
from pathlib import Path

src = Path(sys.argv[1])
dst = Path(sys.argv[2])
text = src.read_text().replace("\\n", "\n")
match = re.search(
    r'JWT_PUBLIC_KEY\s*=\s*"?(-----BEGIN PUBLIC KEY-----.*?-----END PUBLIC KEY-----)"?',
    text,
    re.S,
)
if not match:
    raise SystemExit(f"JWT_PUBLIC_KEY tidak ada di {src}")
pem = match.group(1).strip()
one_line = pem.replace("\n", "\\n")
dst.write_text(
    "# Diisi dari JWT_PUBLIC_KEY API. Jangan taruh kunci privat di sini.\n"
    f'TICKET_PUBLIC_KEY="{one_line}"\n'
    "PORT=8787\n"
)
dst.chmod(0o600)
print(f"wrote {dst} mode 600")
PY
