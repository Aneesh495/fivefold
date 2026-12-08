# Fivefold Build, Verification, and Release Targets

CARGO ?= cargo
NPM ?= npm
DOT ?= dot
BIN ?= target/release/fivefold-cli

.PHONY: all bootstrap doctor build test demo bench acceptance verify docs release \
        prove-threat arena replay proof-verify web-build diagrams clean

all: build

bootstrap:
	@command -v $(CARGO) >/dev/null 2>&1 || (echo "cargo not found" && exit 1)
	@command -v $(NPM) >/dev/null 2>&1 || (echo "npm not found" && exit 1)
	@if [ -d web ] && [ -f web/package.json ]; then cd web && $(NPM) install --no-audit --no-fund; fi

doctor:
	$(CARGO) run --release --bin fivefold-cli -- doctor

build:
	$(CARGO) build --release --workspace
	@if [ -d web ] && [ -f web/package.json ]; then cd web && $(NPM) run build; fi

test:
	$(CARGO) test --workspace

demo:
	$(CARGO) run --release --bin fivefold-cli -- demo --out artifacts/demo

prove-threat:
	$(CARGO) run --release --bin fivefold-cli -- prove-threat --out artifacts/proofs

arena:
	$(CARGO) run --release --bin fivefold-cli -- arena --games 2000 --out artifacts/arena

replay:
	$(CARGO) run --release --bin fivefold-cli -- replay --dir fixtures/replays --out artifacts/replay

proof-verify:
	$(CARGO) run --release --bin fivefold-cli -- proof-verify --bundle artifacts/proofs --negative-controls

bench:
	$(CARGO) run --release --bin fivefold-cli -- bench --out artifacts/bench

acceptance:
	$(CARGO) run --release --bin fivefold-cli -- acceptance --out artifacts/acceptance

verify:
	$(CARGO) run --release --bin fivefold-cli -- verify --bundle artifacts/acceptance --negative-controls

diagrams:
	@mkdir -p docs/diagrams/rendered
	@set -e; for f in docs/diagrams/*.dot; do \
		base=$$(basename "$$f" .dot); \
		$(DOT) -Tsvg "$$f" -o "docs/diagrams/rendered/$$base.svg"; \
	done

docs: diagrams
	$(CARGO) doc --workspace --no-deps

web-build:
	cd web && $(NPM) run build

release:
	@echo "Use GitHub Actions release workflow or scripts/package_release.sh after tag verification."

clean:
	$(CARGO) clean
	rm -rf web/dist artifacts
