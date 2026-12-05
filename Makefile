.PHONY: doctor format check-rust-format check-format check-portable check-shell check-engine check-agent check-desktop check

doctor:
	./scripts/check-toolchain.sh

format:
	cargo fmt --all
	npm --prefix apps/tauri run format

check-rust-format:
	cargo fmt --all --check

check-format: check-rust-format
	npm --prefix apps/tauri run format:check

check-portable: check-rust-format
	cargo clippy --package hermetic-core --all-targets --locked -- -D warnings
	cargo test --package hermetic-core --locked

check-shell: check-rust-format
	cargo clippy --package hermetic-shell --all-targets --locked -- -D warnings
	cargo test --package hermetic-shell --locked -- --test-threads=1

check-engine: check-rust-format
	cargo clippy --package hermetic-engine --all-targets --locked -- -D warnings
	cargo test --package hermetic-engine --locked -- --test-threads=1

check-agent: check-rust-format
	cargo clippy --package hermetic-agent --package hermetic-mcp --all-targets --locked -- -D warnings
	cargo test --package hermetic-agent --package hermetic-mcp --locked -- --test-threads=1

check-desktop: check-format
	npm --prefix apps/tauri run build
	cargo check --manifest-path apps/tauri/src-tauri/Cargo.toml --locked

check: check-portable check-shell check-engine check-agent check-desktop

