.PHONY: doctor format check-rust-format check-format check-portable check-shell check-engine check-agent setup-terminal-prototype build-terminal-prototype run-terminal-prototype build-macos build-release-macos verify-release-macos package-release-macos run-operator smoke-macos check

doctor:
	./scripts/check-toolchain.sh

format:
	cargo fmt --all
	swift format format --in-place --recursive Package.swift apps/macos prototypes/macos-terminal/Package.swift prototypes/macos-terminal/Sources

check-rust-format:
	cargo fmt --all --check

check-format: check-rust-format
	swift format lint --strict --recursive Package.swift apps/macos prototypes/macos-terminal/Package.swift prototypes/macos-terminal/Sources

check-portable: check-rust-format
	cargo clippy --package hermetic-core --package hermetic-ffi --all-targets --locked -- -D warnings
	cargo test --package hermetic-core --package hermetic-ffi --locked

check-shell: check-rust-format
	cargo clippy --package hermetic-shell --all-targets --locked -- -D warnings
	cargo test --package hermetic-shell --locked -- --test-threads=1

check-engine: check-rust-format
	cargo clippy --package hermetic-engine --all-targets --locked -- -D warnings
	cargo test --package hermetic-engine --locked -- --test-threads=1

check-agent: check-rust-format
	cargo clippy --package hermetic-agent --package hermetic-mcp --all-targets --locked -- -D warnings
	cargo test --package hermetic-agent --package hermetic-mcp --locked -- --test-threads=1

setup-terminal-prototype:
	./scripts/setup-swiftterm-prototype.sh

build-terminal-prototype: doctor
	./scripts/build-terminal-prototype.sh

run-terminal-prototype: build-terminal-prototype
	./scripts/run-terminal-prototype.sh

build-macos: doctor
	./scripts/build-macos.sh

build-release-macos: doctor
	./scripts/build-release-macos.sh

verify-release-macos: build-release-macos
	./scripts/verify-release-macos.sh

package-release-macos: verify-release-macos
	./scripts/package-release-macos.sh

run-operator: build-macos
	HERMETIC_OPERATOR_BRIDGE="$(CURDIR)/target/debug/operator-bridge" \
		".build/Hermetic.app/Contents/MacOS/hermetic"

smoke-macos: build-macos
	./scripts/smoke-macos.sh

check: check-portable check-shell check-engine check-agent

