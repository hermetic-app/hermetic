.PHONY: doctor format check-format check-portable build-macos smoke-macos check

doctor:
	./scripts/check-toolchain.sh

format:
	cargo fmt --all
	swift format format --in-place --recursive Package.swift apps/macos

check-format:
	cargo fmt --all --check
	swift format lint --strict --recursive Package.swift apps/macos

check-portable: doctor check-format
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --workspace --locked

build-macos: doctor
	./scripts/build-macos.sh

smoke-macos: build-macos
	./scripts/smoke-macos.sh

check: check-portable smoke-macos

