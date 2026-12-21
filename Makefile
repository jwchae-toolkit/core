.PHONY: install
install:
	cargo build --release
	cp target/release/tk $(HOME)/toolkit/tk
	ln -sf $(HOME)/toolkit/tk $(HOME)/.local/bin/tk
