package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"time"

	"github.com/Atomtomate/wow-forever-addons/companion/internal/dataaddon"
	"github.com/Atomtomate/wow-forever-addons/companion/internal/wire"
)

// rosterJSON is the input form of a roster in the vectors: the hub's shape plus `written`.
func rosterJSON(r wire.Roster, written int64) []byte {
	type char struct {
		Name  string `json:"name"`
		Class string `json:"class"`
		Level int    `json:"level"`
		Main  bool   `json:"main"`
	}
	type member struct {
		Name       string `json:"name"`
		Characters []char `json:"characters"`
	}
	top := struct {
		Written int64    `json:"written"`
		Members []member `json:"members"`
	}{Written: written, Members: []member{}}
	for _, m := range r.Members {
		mm := member{Name: m.Name, Characters: []char{}}
		for _, c := range m.Characters {
			mm.Characters = append(mm.Characters, char{c.Name, c.Class, c.Level, c.Main})
		}
		top.Members = append(top.Members, mm)
	}
	b, _ := json.MarshalIndent(top, "", "  ")
	return append(b, '\n')
}

func member(name string, chars ...wire.RosterChar) wire.RosterMember {
	return wire.RosterMember{Name: name, Characters: chars}
}

func genDataaddon(out files) error {
	var all []byte
	for i := 0; i < 256; i++ {
		all = append(all, byte(i), '1')
	}
	out.put("dataaddon/quote.want", []byte(dataaddon.Quote(string(all))))
	out.put("dataaddon/toc.want", dataaddon.Toc("16001"))
	out.put("dataaddon/toc-list.want", dataaddon.Toc("11508,11507"))

	hostile := []string{`"]]..os.execute("x")..[[`, `\`, "\\1" + "2", "line\nbreak", "nul\x00byte", "del\x7f", `"}, os.exit(1), {"`, "a]]b", `--[[`, "Zoë ü 名前", "tab\there", "\x01\x1f"}
	var hostileMembers []wire.RosterMember
	for _, h := range hostile {
		hostileMembers = append(hostileMembers, member(h, wire.RosterChar{Name: h, Class: h, Level: 3, Main: true}))
	}
	rosters := []struct {
		name    string
		r       wire.Roster
		written int64
	}{
		{"empty", wire.Roster{}, 0},
		{"empty-written", wire.Roster{}, 1763064000},
		{"member-without-characters", wire.Roster{Members: []wire.RosterMember{member("Anna")}}, 7},
		{"levels-and-mains", wire.Roster{Members: []wire.RosterMember{
			member("Anna", wire.RosterChar{Name: "T", Class: "Shaman", Level: 23, Main: true}, wire.RosterChar{Name: "B", Class: "Mage"}),
			member("Berta", wire.RosterChar{Name: "C", Class: "Druid", Level: 0, Main: true}, wire.RosterChar{Name: "D", Class: "Priest", Level: -4}),
		}}, 1763064000},
		{"hostile", wire.Roster{Members: hostileMembers}, 5},
		{"written-max", wire.Roster{Members: []wire.RosterMember{member("A")}}, 9223372036854775807},
		{"written-negative", wire.Roster{Members: []wire.RosterMember{member("A")}}, -5},
	}
	g := newGroup("dataaddon/render")
	for _, c := range rosters {
		stem := g.next(c.name)
		out.put(stem+".roster.json", rosterJSON(c.r, c.written))
		out.put(stem+".Data.lua", dataaddon.Render(c.r, c.written))
	}

	anna := wire.Roster{Members: []wire.RosterMember{member("Anna", wire.RosterChar{Name: "T", Class: "Shaman", Level: 23})}}
	berta := wire.Roster{Members: []wire.RosterMember{member("Berta")}}
	render := func(r wire.Roster, n int64) []byte { return dataaddon.Render(r, n) }
	writes := []struct {
		name string
		old  []byte // nil: no file
		r    wire.Roster
		now  int64
	}{
		{"no-file", nil, anna, 100},
		{"same-except-written", render(anna, 100), anna, 999},
		{"same-same-written", render(anna, 100), anna, 100},
		{"different-list", render(anna, 100), berta, 200},
		{"crlf-old", bytes.ReplaceAll(render(anna, 100), []byte("\n"), []byte("\r\n")), anna, 300},
		{"written-overflow", bytes.Replace(render(anna, 100), []byte("written = 100,"), []byte("written = 99999999999999999999,"), 1), anna, 400},
		{"written-max-i64", render(anna, 9223372036854775807), anna, 5},
		{"old-without-written-line", []byte("ForeverFriendsData = {}\n"), anna, 600},
		{"old-empty", []byte{}, anna, 650},
		{"old-trailing-space", bytes.Replace(render(anna, 100), []byte("written = 100,"), []byte("written = 100, "), 1), anna, 700},
		{"old-no-final-lf", bytes.TrimSuffix(render(anna, 100), []byte("\n")), anna, 800},
		{"old-extra-line", append(render(anna, 100), []byte("-- extra\n")...), anna, 900},
		{"empty-list-over-old", render(anna, 100), wire.Roster{}, 1000},
		{"hostile-names", nil, wire.Roster{Members: hostileMembers}, 1100},
		{"now-zero", nil, anna, 0},
	}
	g = newGroup("dataaddon/write")
	for _, c := range writes {
		stem := g.next(c.name)
		dir, err := os.MkdirTemp("", "golden-write")
		if err != nil {
			return err
		}
		if c.old != nil {
			out.put(stem+"/old.Data.lua", c.old)
			if err := os.WriteFile(filepath.Join(dir, "Data.lua"), c.old, 0o644); err != nil {
				return err
			}
		}
		out.put(stem+"/roster.json", rosterJSON(c.r, 0))
		out.put(stem+"/now", []byte(strconv.FormatInt(c.now, 10)+"\n"))
		if err := dataaddon.Write(dir, c.r, "16001", time.Unix(c.now, 0)); err != nil {
			return fmt.Errorf("%s: %w", c.name, err)
		}
		data, err := os.ReadFile(filepath.Join(dir, "Data.lua"))
		if err != nil {
			return err
		}
		toc, err := os.ReadFile(filepath.Join(dir, "ForeverFriendsData.toc"))
		if err != nil {
			return err
		}
		os.RemoveAll(dir)
		out.put(stem+"/want.Data.lua", data)
		out.put(stem+"/want.toc", toc)
		out.put(stem+"/want.changed", []byte(strconv.FormatBool(c.old == nil || !bytes.Equal(c.old, data))+"\n"))
	}
	return nil
}
