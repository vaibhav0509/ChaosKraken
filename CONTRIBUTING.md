# Contributing

Thanks for helping. For anything larger than a fix, open an issue first.

**Note:** the project has no licence yet. Until one is chosen, please check in an issue before sending substantial code.

## Before a pull request

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --release -- --demo
```

Look at a visual change at 100×30, 120×40 and 160×50.

## Rules that keep ChaosKraken trustworthy

- **Show only what was observed.** No guessed states, and no animation without an event behind it.
- **Metadata only.** Never record or show prompts, commands, arguments, file contents or reasoning.
- **Agent text is untrusted.** It must not reach the terminal with control characters in it.
- **Replay and demo use the live model.** No separate rendering path.
- **State is never colour alone.** Pair it with a symbol and a word.

New logic needs a test in `src/tests.rs`. A new provider belongs in [Pixtuoid](https://github.com/pixtuoid/pixtuoid) as a decoder.

## Screenshots

Images in `docs/assets` come from the real program running the demo:

```sh
python3 -m venv venv && venv/bin/pip install pyte pillow
venv/bin/python tools/capture.py shots.json out/   # format described in the script; GIFs need ffmpeg
venv/bin/python tools/brand.py out/frame.png       # logo, banner, social preview
```

Use only `--demo` for published images, so no real paths or tasks appear. The one exception is `terminals.png`: live mode with a stand-in `claude` that says so on screen.
