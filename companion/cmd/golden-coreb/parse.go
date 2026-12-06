package main

import (
	"os"
	"path/filepath"
	"sort"
	"strings"

	"github.com/Atomtomate/wow-forever-addons/companion/internal/savedvars"
)

// canonValue renders a parsed value in the canonical form.
func canonValue(v savedvars.Value) string {
	switch x := v.(type) {
	case nil:
		return `["nil"]`
	case bool:
		if x {
			return `["b",true]`
		}
		return `["b",false]`
	case float64:
		return num(x)
	case string:
		return `["s",` + qs(x) + `]`
	case *savedvars.Table:
		var b strings.Builder
		b.WriteString(`["t",[`)
		for i := range x.Keys {
			if i > 0 {
				b.WriteByte(',')
			}
			b.WriteString("[" + canonValue(x.Keys[i]) + "," + canonValue(x.Vals[i]) + "]")
		}
		b.WriteString("]]")
		return b.String()
	}
	panic("unknown value type")
}

// canonTop renders the top-level assignments sorted by name, or the syntax error.
func canonTop(src []byte) string {
	top, err := savedvars.Parse(src)
	if err != nil {
		return `{"error":"syntax"}` + "\n"
	}
	var names []string
	for n := range top {
		names = append(names, n)
	}
	sort.Strings(names)
	var b strings.Builder
	b.WriteByte('[')
	for i, n := range names {
		if i > 0 {
			b.WriteByte(',')
		}
		b.WriteString("[" + qs(n) + "," + canonValue(top[n]) + "]")
	}
	b.WriteString("]\n")
	return b.String()
}

func nested(n int) string {
	return "X = " + strings.Repeat("{", n) + strings.Repeat("}", n)
}

func genParse(out files, root string) error {
	sample, err := os.ReadFile(filepath.Join(root, "companion", "internal", "savedvars", "testdata", "sample.lua"))
	if err != nil {
		return err
	}
	lf := strings.ReplaceAll(string(sample), "\r\n", "\n")
	g := newGroup("savedvars/parse")
	cases := []struct{ name, src string }{
		{"sample", lf},
		{"sample-crlf", strings.ReplaceAll(lf, "\n", "\r\n")},
		{"crlf-after-comment", "X = 1 -- comment\r\n"},
		{"crlf-in-table", "X = { 1, -- [1]\r\n 2 } -- end"},
		{"crlf-backslash-in-string", "X = \"a\\\r\nb\"\r\n"},
		{"cr-backslash-alone", "X = \"a\\\rb\""},
		{"lf-backslash-in-string", "X = \"a\\\nb\""},
		{"raw-cr-in-string", "X = \"a\rb\""},
		{"raw-lf-in-string", "X = \"a\nb\""},
		{"escapes", "X = { \"a\\\"b\\\\c\\n\\065\\0661\\a\" }\n"},
		{"escape-simple-set", `X = "\n\t\r\a\b\f\v\\\""`},
		{"escape-0661", `X = "\0661"`},
		{"escape-255", `X = "\255"`},
		{"escape-256", `X = "\256"`},
		{"escape-unknown-keeps-char", `X = "\q\z\x41"`},
		{"escape-nul", `X = "a\0b"`},
		{"escape-at-end", "X = \"abc\\"},
		{"string-unclosed", `X = "abc`},
		{"invalid-utf8", "X = \"\xff\xfe ok \xc3\xa9 \xe2\x82\"\n"},
		{"high-bytes", "X = \"Zoë ü 名前\"\n"},
		{"number-1e999", "X = 1e999"},
		{"number-neg-1e999", "X = -1e999"},
		{"number-1e-400", "X = 1e-400"},
		{"number-neg-zero", "X = -0"},
		{"number-1-dot", "X = 1."},
		{"number-dot-5", "X = .5"},
		{"number-neg-dot-5", "X = -.5"},
		{"number-exp", "X = { 1e3, 1E3, 1e+3, 1e-3, 2.5e2 }"},
		{"number-big", "X = { 9007199254740992, 9007199254740993, 123456789012345678901234567890, -4611686018427387904 }"},
		{"number-minus-alone", "X = -"},
		{"number-dot-alone", "X = ."},
		{"number-1e-alone", "X = 1e"},
		{"number-1e-plus-alone", "X = 1e+"},
		{"number-two-dots", "X = 1.2.3"},
		{"number-hex", "X = 0x1F"},
		{"number-then-name", "X = 12abc"},
		{"positional-and-mixed", "X = { 1, 2, a = 3, 4, [10] = 5, \"six\" }"},
		{"no-separators", "X = {1 2}\nY = {a=1 b=2}\nZ = {1 a=2 3}"},
		{"semicolon-separators", "X = {1; 2; a = 3;}\nY = 1;Z = 2;"},
		{"key-nil-bool-table", "X = { [nil] = 1, [true] = 2, [{}] = 3, [false] = 4, [{1}] = 5 }"},
		{"key-float-and-string", "X = { [1.5] = 1, [\"k\"] = 2, [-0] = 3 }"},
		{"key-spaced", "X = { [ 1 ] = 2, a --c\n = 3, [\"b\"]\n=\n4 }"},
		{"key-double-equals", "X = { a == 1 }"},
		{"key-ident-no-equals", "X = { a }"},
		{"key-ident-true", "X = { true, false, nil }"},
		{"key-missing-bracket", "X = { [1 = 2 }"},
		{"key-missing-equals", "X = { [1] 2 }"},
		{"duplicate-top-level", "X = 1\nX = 2\nY = 3\nX = { 4 }\n"},
		{"nested", "X = { { { a = { b = { 1, { 2 } } } } } }"},
		{"depth-32", nested(32)},
		{"depth-33", nested(33)},
		{"depth-33-in-key", "X = { [" + strings.Repeat("{", 32) + strings.Repeat("}", 32) + "] = 1 }"},
		{"comment-line", "-- header\nX = 1 -- trailing\n-- footer"},
		{"comment-long-form-is-line", "X = 1 --[[ not long\nY = 2"},
		{"comment-long-at-top", "--[[ long\ncomment ]]\nX = 1"},
		{"comment-in-table-last-item", "X = { 1, -- a\n 2 -- b\n }"},
		{"comment-cr-only-ends-nothing", "X = 1 -- a\rY = 2\n"},
		{"comment-dash-single", "X = 1 - 2"},
		{"literal-true-false-nil", "A = true\nB = false\nC = nil\nD = { true, false, nil }\n"},
		{"ident-with-digits-underscore", "_a1 = 1\nB_2 = 2\n"},
		{"bare-name-value", "X = foo"},
		{"bare-name-prefix", "X = trueish"},
		{"no-name", "= 5"},
		{"no-equals", "X"},
		{"no-equals-2", "X 5"},
		{"no-value", "X ="},
		{"table-unclosed", "X = {"},
		{"table-unclosed-key", "X = { a ="},
		{"table-after-comma-eof", "X = { 1,"},
		{"long-bracket", "X = [[long]]"},
		{"long-bracket-eq", "X = [==[long]==]"},
		{"single-quote", "X = 'single'"},
		{"stray-backslash", "X = \\"},
		{"stray-after-value", "X = 1 2"},
		{"stray-brace", "X = 1 }"},
		{"empty", ""},
		{"whitespace-only", " \t\r\n "},
		{"comment-only", "-- nothing"},
		{"truncated-sample", lf[:strings.Index(lf, "[\"log\"]")]},
		{"truncated-sample-mid-string", lf[:strings.Index(lf, "Everlook\"")+4]},
		{"nul-byte-outside-string", "X = 1\x00"},
		{"bom", "\xef\xbb\xbfX = 1"},
		{"tab-and-cr-whitespace", "X\t=\r\t1\r\n"},
	}
	for _, c := range cases {
		stem := g.next(c.name)
		out.put(stem+".lua", []byte(c.src))
		out.put(stem+".want", []byte(canonTop([]byte(c.src))))
	}
	return nil
}
