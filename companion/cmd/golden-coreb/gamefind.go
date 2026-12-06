package main

import (
	"path/filepath"
	"strings"

	"github.com/Atomtomate/wow-forever-addons/companion/internal/gamefind"
)

// genGamefind writes gamefind/normalize.want and gamefind/running.want. Both are Unix-style:
// the generator runs on Linux. The Windows style and the Wine rules, which Go does not have, are
// covered by the Rust unit tests.
//
//	normalize.want  dirs joined by "|" TAB input TAB result ("-" for none)
//	running.want    game TAB fold (0|1) TAB images joined by "|" TAB result (0|1)
func genGamefind(out files) {
	isDirOf := func(dirs []string) func(string) bool {
		return func(p string) bool {
			for _, d := range dirs {
				if filepath.Clean(d) == filepath.Clean(p) {
					return true
				}
			}
			return false
		}
	}
	wow := "games/World of Warcraft"
	game := wow + "/_forever_"
	norm := []struct {
		dirs  []string
		input string
	}{
		{[]string{game + "/Interface"}, game},
		{[]string{game + "/Interface"}, `"` + game + `"`},
		{[]string{game + "/Interface"}, "'" + game + "'"},
		{[]string{game + "/Interface"}, "  " + wow + " "},
		{[]string{game + "/Interface"}, "'" + wow + "/'"},
		{[]string{game + "/Interface"}, ` " ` + wow + ` " `},
		{[]string{game + "/WTF"}, wow},
		{[]string{game + "/WTF"}, game + "/"},
		{[]string{game + "/Interface"}, game + "/./"},
		{[]string{game + "/Interface"}, wow + "/x/../_forever_"},
		{[]string{game + "/Interface"}, "games//World of Warcraft///_forever_"},
		{[]string{game + "/Interface"}, ""},
		{[]string{game + "/Interface"}, "   "},
		{[]string{game + "/Interface"}, `""`},
		{[]string{game + "/Interface"}, `'  '`},
		{[]string{game + "/Interface"}, "nowhere"},
		{[]string{game + "/Interface"}, "games"},
		{[]string{game + "/Interface"}, "."},
		{[]string{game + "/Interface"}, wow + "/_forever_x"},
		{[]string{game + "/Interface"}, "games/world of warcraft/_forever_"},
		// Both the folder and its child are game folders: the folder itself wins.
		{[]string{wow + "/WTF", game + "/WTF"}, wow},
		{[]string{"/a/WTF"}, "/a"},
		{[]string{"/a/_forever_/WTF"}, "/a/"},
		{[]string{"x/Interface"}, "x/../x"},
		{[]string{".../WTF"}, "..."},
		{[]string{"a b/Interface"}, "  a b  "},
		{[]string{"d/WTF"}, "\"'d'\""},
		{[]string{"d/WTF"}, "'\"d\"'"},
		{[]string{"/WTF"}, "/"},
		{[]string{"/_forever_/Interface"}, "/"},
	}
	var nb strings.Builder
	for _, c := range norm {
		got, ok := gamefind.Normalize(c.input, isDirOf(c.dirs))
		if !ok {
			got = "-"
		}
		nb.WriteString(strings.Join(c.dirs, "|") + "\t" + c.input + "\t" + got + "\n")
	}
	out.put("gamefind/normalize.want", []byte(nb.String()))

	run := []struct {
		game   string
		fold   bool
		images []string
	}{
		{"games/_forever_", false, []string{"other/x", "games/_forever_/Wow.exe"}},
		{"games/_forever_", false, []string{"games/_forever_x/Wow.exe", "games/_forever_"}},
		{"games/_forever_", false, []string{"games/_FOREVER_/Wow.exe"}},
		{"games/_forever_", true, []string{"games/_FOREVER_/Wow.exe"}},
		{"games/_forever_", true, nil},
		{"games/_forever_", false, nil},
		{"games/_forever_", false, []string{"games/_forever_/sub/dir/x"}},
		{"games/_forever_", false, []string{"games//_forever_//Wow.exe"}},
		{"games/_forever_", false, []string{"games/x/../_forever_/Wow.exe"}},
		{"games/_forever_/", false, []string{"games/_forever_/Wow.exe"}},
		{"games/_forever_", false, []string{"/games/_forever_/Wow.exe"}},
		{"/games/_forever_", false, []string{"/games/_forever_/Wow.exe"}},
		{"/games/_forever_", false, []string{"/games/_forever_"}},
		{"/games/_forever_", false, []string{"/games/_forever_/"}},
		{"/games/_forever_", false, []string{"/games/_forever_/.."}},
		{"/games/_forever_", false, []string{"/games/_forever_ x/Wow.exe"}},
		{"/games/_forever_", true, []string{"/GAMES/_Forever_/WOW.EXE"}},
		{"/games/_forever_", false, []string{"/GAMES/_Forever_/WOW.EXE"}},
		{"/games/_forever_", false, []string{"/proc/1/exe", "/usr/bin/bash", "/games/_forever_/Wow.exe"}},
		{"/home/deck/_forever_", false, []string{"/home/deck/_forever_notes/Wow.exe"}},
		{"/", false, []string{"/bin/sh"}},
		{".", false, []string{"./x"}},
		{"a", false, []string{"a/b"}},
		{"a", false, []string{"a"}},
	}
	var rb strings.Builder
	for _, c := range run {
		fold, res := "0", "0"
		if c.fold {
			fold = "1"
		}
		if gamefind.Running(c.images, c.game, c.fold) {
			res = "1"
		}
		rb.WriteString(c.game + "\t" + fold + "\t" + strings.Join(c.images, "|") + "\t" + res + "\n")
	}
	out.put("gamefind/running.want", []byte(rb.String()))
}
