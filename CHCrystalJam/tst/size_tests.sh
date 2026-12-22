#!/bin/sh
# Automated boundary and failure checks for tst/size-check.sh.
# Uses build/yxu1-size-tests for disposable fixtures.

set -u

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
check="$here/size-check.sh"
tmp="build/yxu1-size-tests"
fails=0

fail() {
	printf 'FAIL: %s\n' "$1" >&2
	fails=$((fails + 1))
}

pass() {
	printf 'PASS: %s\n' "$1"
}

expect_ok() {
	desc=$1; shift
	if out=$(sh "$check" "$@" 2>&1); then
		pass "$desc"
	else
		fail "$desc (unexpected exit, output: $out)"
	fi
}

expect_fail() {
	desc=$1; pattern=$2; shift 2
	if out=$(sh "$check" "$@" 2>&1); then
		fail "$desc (unexpected pass; output: $out)"
	elif printf '%s' "$out" | grep -q "$pattern"; then
		pass "$desc"
	else
		fail "$desc (missing message '$pattern'; output: $out)"
	fi
}

rm -rf "$tmp"
mkdir -p "$tmp"

# Direct boundary values (no artifacts).
expect_ok   'boundary 50432 binary + 18416 RAM accepted' --bin-bytes 50432 --static-ram 18416
expect_fail 'boundary 50433 binary rejected' 'binary extent 50433 exceeds limit 50432' --bin-bytes 50433 --static-ram 18416
expect_fail 'boundary 18417 static RAM rejected' 'static RAM 18417 exceeds limit 18416' --bin-bytes 50432 --static-ram 18417

# Measurement mode with fake size tool and real files.
fake_tool="$tmp/fake-size"
cat > "$fake_tool" <<EOF
#!/bin/sh
# Emit sections chosen by $tmp/sections so tests hit exact sums.
case "\$1" in
  -A)
    set -- \$(cat "$tmp/sections")
    printf '.text %s\n.data %s\n.bss %s\n' "\$1" "\$2" "\$3"
    ;;
  *) exit 1 ;;
esac
EOF
chmod +x "$fake_tool"
: > "$tmp/fake.elf"
dd if=/dev/zero of="$tmp/pass.bin" bs=1 count=0 seek=50432 2>/dev/null
dd if=/dev/zero of="$tmp/fail.bin" bs=1 count=0 seek=50433 2>/dev/null

printf '1000 100 18316 x\n' > "$tmp/sections"
expect_ok 'measured 50432 bin + 18416 static RAM accepted' \
	--tool "$fake_tool" --elf "$tmp/fake.elf" --bin "$tmp/pass.bin"
expect_fail 'measured 50433 bin rejected' 'binary extent 50433 exceeds limit 50432' \
	--tool "$fake_tool" --elf "$tmp/fake.elf" --bin "$tmp/fail.bin"
printf '1000 100 18317 x\n' > "$tmp/sections"
expect_fail 'measured 18417 static RAM rejected' 'static RAM 18417 exceeds limit 18416' \
	--tool "$fake_tool" --elf "$tmp/fake.elf" --bin "$tmp/pass.bin"
printf '50945 0 0 x\n' > "$tmp/sections"
expect_ok 'flash over platform limit is report-only' \
	--tool "$fake_tool" --elf "$tmp/fake.elf" --bin "$tmp/pass.bin"
printf '1000 100 18316 x\n' > "$tmp/sections"
dd if=/dev/zero of="$tmp/onepage.bin" bs=1 count=0 seek=50500 2>/dev/null
if out=$(sh "$check" --tool "$fake_tool" --elf "$tmp/fake.elf" --bin "$tmp/onepage.bin" 2>&1); then
	fail 'one-page binary rejection (unexpected pass)'
elif printf '%s' "$out" | grep -q 'saving: one page (no power-loss redundancy)'; then
	pass 'one-page saving status preserved in report'
else
	fail "one-page saving status missing (output: $out)"
fi

# Malformed tool output must fail rather than parse missing sections as zero.
bad_tool="$tmp/bad-size"
cat > "$bad_tool" <<'EOF'
#!/bin/sh
printf '.text 1000\n.data 100\n'
EOF
chmod +x "$bad_tool"
expect_fail 'missing .bss section rejected' 'could not parse size output' \
	--tool "$bad_tool" --elf "$tmp/fake.elf" --bin "$tmp/pass.bin"
cat > "$bad_tool" <<'EOF'
#!/bin/sh
exit 0
EOF
chmod +x "$bad_tool"
expect_fail 'empty size tool output rejected' 'could not parse size output' \
	--tool "$bad_tool" --elf "$tmp/fake.elf" --bin "$tmp/pass.bin"
cat > "$bad_tool" <<'EOF'
#!/bin/sh
printf '.text abc\n.data 100\n.bss 100\n'
EOF
chmod +x "$bad_tool"
expect_fail 'non-numeric size section rejected' 'could not parse size output' \
	--tool "$bad_tool" --elf "$tmp/fake.elf" --bin "$tmp/pass.bin"

# Missing inputs must fail cleanly with explicit messages.
expect_fail 'missing size tool rejected' 'measurement tool not found or not executable' \
	--tool "$tmp/no-such-size" --elf "$tmp/fake.elf" --bin "$tmp/pass.bin"
expect_fail 'empty size tool rejected' 'missing measurement tool' \
	--tool "" --elf "$tmp/fake.elf" --bin "$tmp/pass.bin"
expect_fail 'missing ELF rejected' 'ELF not found or not readable' \
	--tool "$fake_tool" --elf "$tmp/no-such-elf" --bin "$tmp/pass.bin"
expect_fail 'missing BIN rejected' 'BIN not found or not readable' \
	--tool "$fake_tool" --elf "$tmp/fake.elf" --bin "$tmp/no-such-bin"
expect_fail 'missing --elf rejected' 'missing ELF artifact' \
	--tool "$fake_tool" --bin "$tmp/pass.bin"
expect_fail 'missing --bin rejected' 'missing binary artifact' \
	--tool "$fake_tool" --elf "$tmp/fake.elf"

rm -rf "$tmp"

if [ "$fails" -ne 0 ]; then
	printf 'size-tests: %d failure(s)\n' "$fails" >&2
	exit 1
fi
printf 'size-tests: all checks passed\n'
