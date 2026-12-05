.PHONY: doctor format check-rust-format check-format check-portable check-shell check-engine check-agent check-desktop check archive-doctor archive-check-format archive-check-ffi archive-setup-terminal-prototype archive-build-terminal-prototype archive-run-terminal-prototype archive-build-macos archive-build-release-macos archive-verify-release-macos archive-package-release-macos archive-run-operator archive-smoke-macos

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

archive-doctor:
	./scripts/check-toolchain.sh --appkit

archive-check-format: check-rust-format
	swift format lint --strict --recursive Package.swift apps/macos prototypes/macos-terminal/Package.swift prototypes/macos-terminal/Sources

archive-check-ffi: check-rust-format
	cargo clippy --package hermetic-ffi --all-targets --locked -- -D warnings
	cargo test --package hermetic-ffi --locked

archive-setup-terminal-prototype:
	./scripts/setup-swiftterm-prototype.sh

archive-build-terminal-prototype: archive-doctor
	./scripts/build-terminal-prototype.sh

archive-run-terminal-prototype: archive-build-terminal-prototype
	./scripts/run-terminal-prototype.sh

archive-build-macos: archive-doctor
	./scripts/build-macos.sh

archive-build-release-macos: archive-doctor
	./scripts/build-release-macos.sh

archive-verify-release-macos: archive-build-release-macos
	./scripts/verify-release-macos.sh

archive-package-release-macos: archive-verify-release-macos
	./scripts/package-release-macos.sh

archive-run-operator: archive-build-macos
	HERMETIC_OPERATOR_BRIDGE="$(CURDIR)/target/debug/operator-bridge" \
		".build/Hermetic.app/Contents/MacOS/hermetic"

archive-smoke-macos: archive-build-macos
	./scripts/smoke-macos.sh

check: check-portable check-shell check-engine check-agent check-desktop

