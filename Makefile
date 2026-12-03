.PHONY: test build seed web-build judge-check

test:
	cargo test --workspace

build:
	cargo build --workspace

seed:
	cargo run -q -p alarina-cli -- seed-vouchers --db ./data/alarina.sqlite

web-build:
	cd web && pnpm install && pnpm build

judge-check:
	cargo run -q -p alarina-cli -- judge-check --base-url http://127.0.0.1:4020
