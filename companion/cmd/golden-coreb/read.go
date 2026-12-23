package main

import (
	"encoding/json"
	"fmt"
	"strings"
	"testing/fstest"

	"github.com/Atomtomate/wow-forever-addons/companion/internal/savedvars"
	"github.com/Atomtomate/wow-forever-addons/companion/internal/wire"
)

// lossy is what encoding/json makes of a string with bytes that are not UTF-8: one U+FFFD for
// each such byte. The Rust Character holds a String made the same way.
func lossy(s string) string {
	b, _ := json.Marshal(s)
	var out string
	_ = json.Unmarshal(b, &out)
	return out
}

func problemKind(msg string) string {
	switch {
	case msg == "":
		return ""
	case strings.HasPrefix(msg, savedvars.ErrSyntax.Error()):
		return "syntax"
	case strings.HasPrefix(msg, "no ForeverFriendsDB"):
		return "nodb"
	case strings.HasPrefix(msg, "unknown format version"):
		return "version"
	case strings.HasPrefix(msg, "file is larger"):
		return "toolarge"
	}
	return "io"
}

func canonChar(c wire.Character) string {
	var sk []string
	for _, s := range c.Skills {
		sk = append(sk, fmt.Sprintf("[%d,%d,%d]", s.ID, s.Rank, s.Max))
	}
	return fmt.Sprintf("[%s,%s,%s,%s,%d,%d,%d,[%s]]", qs(lossy(c.Name)), qs(lossy(c.Realm)), qs(lossy(c.Class)),
		qs(lossy(c.Race)), c.RaceID, c.Level, c.Seen, strings.Join(sk, ","))
}

// canonSnapshot is the canonical form of what Read found, without the fingerprints (they hold
// modification times):
//
//	{"files":[[path,ok,kind],...],"characters":[[name,realm,class,race,race_id,level,seen,[[id,rank,max],...]],...]}
func canonSnapshot(s savedvars.Snapshot) string {
	var files, chars []string
	for _, f := range s.Files {
		files = append(files, fmt.Sprintf("[%s,%t,%s]", qs(f.Path), f.OK, qs(problemKind(f.Problem))))
	}
	for _, c := range s.Characters {
		chars = append(chars, canonChar(c))
	}
	return `{"files":[` + strings.Join(files, ",") + `],"characters":[` + strings.Join(chars, ",") + "]}\n"
}

func acct(name string) string { return "WTF/Account/" + name + "/SavedVariables/ForeverFriends.lua" }

func dbText(body string) string {
	return "ForeverFriendsDB = { version = 1, characters = { " + body + " } }"
}

func chEntry(name, realm string, seen int, extra string) string {
	return fmt.Sprintf(`["%s-%s"] = { name = "%s", realm = "%s", class = "SHAMAN", level = 20, seen = %d, %s },`,
		name, realm, name, realm, seen, extra)
}

func genRead(out files) error {
	var many strings.Builder
	for i := 0; i < 51; i++ {
		many.WriteString(chEntry(fmt.Sprintf("C%02d", i), "R", 1000+i, ""))
	}
	many.WriteString(chEntry("TooLong", strings.Repeat("r", 65), 9999, ""))
	var sk strings.Builder
	for i := 0; i < 41; i++ {
		fmt.Fprintf(&sk, `{ id = %d, name = "n", rank = 1, max = 75 },`, 100+i)
	}
	many.WriteString(chEntry("Skilled", "R", 5000, "skills = { "+sk.String()+" }"))

	long := strings.Repeat("x", 64)
	cases := []struct {
		name  string
		files map[string]string
	}{
		{"merge-newer-seen-wins", map[string]string{
			acct("A"): dbText(chEntry("Thrall", "R", 100, `race = "Orc"`) + chEntry("OnlyA", "R", 50, "")),
			acct("B"): dbText(chEntry("Thrall", "R", 200, `race = "Troll"`)),
		}},
		{"merge-older-seen-loses", map[string]string{
			acct("A"): dbText(chEntry("Thrall", "R", 300, `race = "Orc"`)),
			acct("B"): dbText(chEntry("Thrall", "R", 200, `race = "Troll"`)),
		}},
		{"merge-tie-first-path-wins", map[string]string{
			acct("B"): dbText(chEntry("Thrall", "R", 200, `race = "Troll"`)),
			acct("A"): dbText(chEntry("Thrall", "R", 200, `race = "Orc"`)),
		}},
		{"caps", map[string]string{acct("A"): dbText(many.String())}},
		{"entry-without-skills", map[string]string{acct("A"): dbText(chEntry("Nosk", "R", 5, ""))}},
		{"skills-empty-table", map[string]string{acct("A"): dbText(chEntry("Empty", "R", 5, "skills = {}"))}},
		{"skills-gaps-and-junk", map[string]string{acct("A"): dbText(chEntry("Gappy", "R", 5, `skills = {
			{ id = 1, rank = 2, max = 3 }, 7, { rank = 4 }, { id = 9.5 }, { id = 5 }, { id = 6, rank = 3000000000, max = "x" },
			[9] = { id = 99 } }`))}},
		{"skills-not-a-list", map[string]string{acct("A"): dbText(chEntry("Keyed", "R", 5, `skills = { a = { id = 1 }, [2] = { id = 2 } }`))}},
		{"skills-not-a-table", map[string]string{acct("A"): dbText(chEntry("Str", "R", 5, `skills = "none"`))}},
		{"version-2", map[string]string{acct("A"): "ForeverFriendsDB = { version = 2, characters = {} }"}},
		{"version-0-and-1.5-and-string", map[string]string{
			acct("A"): "ForeverFriendsDB = { version = 0, characters = {} }",
			acct("B"): "ForeverFriendsDB = { version = 1.5, characters = {} }",
			acct("C"): `ForeverFriendsDB = { version = "1", characters = {} }`,
			acct("D"): "ForeverFriendsDB = { characters = {} }",
			acct("E"): "ForeverFriendsDB = { version = 1.0, characters = {} }",
			acct("F"): "ForeverFriendsDB = { version = -0, characters = {} }",
		}},
		{"no-db", map[string]string{acct("A"): "OtherVar = 7"}},
		{"db-not-a-table", map[string]string{acct("A"): "ForeverFriendsDB = 5"}},
		{"db-only-version", map[string]string{acct("A"): "ForeverFriendsDB = { version = 1 }"}},
		{"characters-not-a-table", map[string]string{acct("A"): "ForeverFriendsDB = { version = 1, characters = 5 }"}},
		{"half-written", map[string]string{
			acct("A"): "ForeverFriendsDB = { version = 1, characters = { [\"X-R\"] = { name = ",
			acct("B"): dbText(chEntry("Good", "R", 5, "")),
		}},
		{"empty-file", map[string]string{acct("A"): ""}},
		{"no-class-and-not-a-table", map[string]string{
			acct("D"): dbText(`["noclass"] = { name = "N", realm = "R" }, ["notable"] = 3, ["classempty"] = { name = "N", realm = "R", class = "" },`),
			acct("C"): dbText(chEntry("Good", "R", 5, "")),
		}},
		{"non-string-key", map[string]string{acct("A"): dbText(`[1] = { name = "N", realm = "R", class = "C" }, [true] = { name = "T", realm = "R", class = "C" },` + chEntry("Ok", "R", 5, ""))}},
		{"oversize-fields", map[string]string{acct("A"): dbText(
			chEntry(long, "R", 10, "") + // 64 bytes: kept
				chEntry(long+"y", "R", 9, "") + // 65: left out
				fmt.Sprintf(`["race"] = { name = "Rc", realm = "R", class = "C", race = "%s", seen = 8 },`, long+"y") +
				fmt.Sprintf(`["race64"] = { name = "Rd", realm = "R", class = "C", race = "%s", seen = 7 },`, long) +
				fmt.Sprintf(`["class"] = { name = "Cl", realm = "R", class = "%s", seen = 6 },`, long+"y"))}},
		{"multibyte-lengths-are-bytes", map[string]string{acct("A"): dbText(
			fmt.Sprintf(`["m1"] = { name = "%s", realm = "R", class = "C", seen = 5 },`, strings.Repeat("ö", 32)) +
				fmt.Sprintf(`["m2"] = { name = "%s", realm = "R", class = "C", seen = 4 },`, strings.Repeat("ö", 33)))}},
		{"invalid-utf8", map[string]string{acct("A"): dbText(
			"[\"bad\"] = { name = \"A\xffB\xe2\x82\", realm = \"R\xc3\", class = \"\x80C\", race = \"\xf0\x9f\x98\", seen = 5 },")}},
		{"ints-and-defaults", map[string]string{acct("A"): dbText(
			`["a"] = { name = "A", realm = "R", class = "C", level = 20.5, seen = 2147483648 },` +
				`["b"] = { name = "B", realm = "R", class = "C", level = -3, seen = 2147483649 },` +
				`["c"] = { name = "C", realm = "R", class = "C", level = 2147483648, seen = -0 },` +
				`["d"] = { name = "D", realm = "R", class = "C", level = "9", seen = "9" },` +
				`["e"] = { name = "E", realm = "R", class = "C", race = 5, seen = 1e3 },`)}},
		{"repeated-key-later-entry-wins", map[string]string{acct("A"): dbText(
			chEntry("Same", "R", 900, `race = "Orc"`) + chEntry("Same", "R", 5, `race = "Troll"`))}},
		{"repeated-key-across-three-files", map[string]string{
			acct("A"): dbText(chEntry("Same", "R", 10, `race = "A"`)),
			acct("B"): dbText(chEntry("Same", "R", 30, `race = "B"`)),
			acct("C"): dbText(chEntry("Same", "R", 30, `race = "C"`)),
		}},
		{"sort-by-seen-then-name-realm", map[string]string{acct("A"): dbText(
			chEntry("b", "R", 10, "") + chEntry("a", "R", 10, "") + chEntry("B", "R", 10, "") +
				chEntry("a", "Q", 10, "") + chEntry("z", "R", 11, "") + chEntry("a", "", 10, "") + chEntry("aa", "R", 10, ""))}},
		{"account-star-matches-dot-and-plain", map[string]string{
			"WTF/Account/.hidden/SavedVariables/ForeverFriends.lua": dbText(chEntry("Dot", "R", 7, "")),
			"WTF/Account/plainfile":                                 "not a folder",
			acct("B"):                                               dbText(chEntry("Bee", "R", 8, "")),
			acct("a"):                                               dbText(chEntry("Lower", "R", 9, "")),
			"WTF/Account/Other/SavedVariables/NotOurs.lua": "x",
			"WTF/Account/NoSV/readme.txt":                  "x",
		}},
		{"unrelated-files-only", map[string]string{"WTF/Config.wtf": "x", "Interface/AddOns/x.lua": "y"}},
		{"nothing", map[string]string{".keep": ""}},
		{"race-id", map[string]string{acct("A"): dbText(
			chEntry("With", "R", 9, `race = "Skyborne", race_id = 95`) + chEntry("Without", "R", 8, `race = "Orc"`) +
				chEntry("Text", "R", 7, `race = "Orc", race_id = "2"`) + chEntry("Fraction", "R", 6, `race_id = 2.5`) +
				chEntry("Negative", "R", 5, `race_id = -2`) + chEntry("Zero", "R", 4, `race_id = 0`) +
				chEntry("Largest", "R", 3, `race_id = 2147483648`) + chEntry("TooLarge", "R", 2, `race_id = 2147483649`))}},
	}
	g := newGroup("savedvars/read")
	for _, c := range cases {
		stem := g.next(c.name)
		m := fstest.MapFS{}
		for p, content := range c.files {
			out.put(stem+"/tree/"+p, []byte(content))
			m[p] = &fstest.MapFile{Data: []byte(content)}
		}
		out.put(stem+"/want", []byte(canonSnapshot(savedvars.Read(m))))
	}
	return nil
}
