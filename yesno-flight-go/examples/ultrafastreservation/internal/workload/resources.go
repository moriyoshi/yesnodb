package workload

import (
	"bufio"
	"context"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"strconv"
	"strings"
	"sync"
	"time"
)

// ResourceSample is one CPU/memory observation of the database process.
type ResourceSample struct {
	T      float64 `json:"t"`       // seconds since run start
	CPUPct float64 `json:"cpu_pct"` // 100 = one core
	MemMiB float64 `json:"mem_mib"`
}

// Sampler collects ResourceSamples in the background.
type Sampler struct {
	mu      sync.Mutex
	samples []ResourceSample
	Target  string `json:"target"`
}

// Samples returns what has been collected.
func (s *Sampler) Samples() []ResourceSample {
	s.mu.Lock()
	defer s.mu.Unlock()
	return append([]ResourceSample(nil), s.samples...)
}

func (s *Sampler) add(r ResourceSample) {
	s.mu.Lock()
	s.samples = append(s.samples, r)
	s.mu.Unlock()
}

// StartSampler samples target until ctx is done. target is
// "docker:<container>", "pid:<pid>", "self", or "" (disabled).
func StartSampler(ctx context.Context, target string, start time.Time) (*Sampler, error) {
	s := &Sampler{Target: target}
	kind, arg, _ := strings.Cut(target, ":")
	switch kind {
	case "":
		return s, nil
	case "docker":
		cmd := exec.CommandContext(ctx, "docker", "stats", "--format", "{{json .}}", arg)
		out, err := cmd.StdoutPipe()
		if err != nil {
			return nil, err
		}
		if err := cmd.Start(); err != nil {
			return nil, err
		}
		go func() {
			defer cmd.Wait()
			sc := bufio.NewScanner(out)
			for sc.Scan() {
				// docker stats streams with terminal control codes between frames.
				line := sc.Text()
				i, j := strings.IndexByte(line, '{'), strings.LastIndexByte(line, '}')
				if i < 0 || j < i {
					continue
				}
				line = line[i : j+1]
				var row struct{ CPUPerc, MemUsage string }
				if json.Unmarshal([]byte(line), &row) != nil {
					continue
				}
				cpu, _ := strconv.ParseFloat(strings.TrimSuffix(row.CPUPerc, "%"), 64)
				mem, _ := parseSize(strings.TrimSpace(strings.Split(row.MemUsage, "/")[0]))
				s.add(ResourceSample{T: time.Since(start).Seconds(), CPUPct: cpu, MemMiB: mem / (1 << 20)})
			}
		}()
		return s, nil
	case "self", "pid":
		pid := os.Getpid()
		if kind == "pid" {
			var err error
			if pid, err = strconv.Atoi(arg); err != nil {
				return nil, fmt.Errorf("bad pid %q", arg)
			}
		}
		go s.procLoop(ctx, pid, start)
		return s, nil
	}
	return nil, fmt.Errorf("unknown sampler target %q", target)
}

func (s *Sampler) procLoop(ctx context.Context, pid int, start time.Time) {
	const hz = 100.0 // USER_HZ on Linux
	prevT, prevTicks := time.Now(), procTicks(pid)
	t := time.NewTicker(time.Second)
	defer t.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case <-t.C:
		}
		now, ticks := time.Now(), procTicks(pid)
		cpu := (ticks - prevTicks) / hz / now.Sub(prevT).Seconds() * 100
		prevT, prevTicks = now, ticks
		s.add(ResourceSample{T: now.Sub(start).Seconds(), CPUPct: cpu, MemMiB: procRSS(pid)})
	}
}

func procTicks(pid int) float64 {
	b, err := os.ReadFile(fmt.Sprintf("/proc/%d/stat", pid))
	if err != nil {
		return 0
	}
	// Fields after the parenthesized comm; utime and stime are 14 and 15.
	s := string(b)
	if i := strings.LastIndexByte(s, ')'); i >= 0 {
		s = s[i+2:]
	}
	f := strings.Fields(s)
	if len(f) < 13 {
		return 0
	}
	u, _ := strconv.ParseFloat(f[11], 64)
	st, _ := strconv.ParseFloat(f[12], 64)
	return u + st
}

func procRSS(pid int) float64 {
	b, err := os.ReadFile(fmt.Sprintf("/proc/%d/statm", pid))
	if err != nil {
		return 0
	}
	f := strings.Fields(string(b))
	if len(f) < 2 {
		return 0
	}
	pages, _ := strconv.ParseFloat(f[1], 64)
	return pages * float64(os.Getpagesize()) / (1 << 20)
}

func parseSize(s string) (float64, error) {
	units := []struct {
		suf string
		mul float64
	}{{"GiB", 1 << 30}, {"MiB", 1 << 20}, {"KiB", 1 << 10}, {"GB", 1e9}, {"MB", 1e6}, {"kB", 1e3}, {"B", 1}}
	for _, u := range units {
		if strings.HasSuffix(s, u.suf) {
			v, err := strconv.ParseFloat(strings.TrimSuffix(s, u.suf), 64)
			return v * u.mul, err
		}
	}
	return strconv.ParseFloat(s, 64)
}
