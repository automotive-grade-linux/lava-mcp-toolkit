// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

package main

import (
	"encoding/json"
	"fmt"
	"os"
	"sync"
)

// UserMapping binds one MCP-side bearer token to one LAVA identity.
type UserMapping struct {
	MCPToken  string `json:"mcp_token"`
	Name      string `json:"name"`
	LavaURL   string `json:"lava_url"`
	LavaToken string `json:"lava_token"`
}

// UserStore is a concurrency-safe, reloadable lookup table keyed by MCP token.
type UserStore struct {
	mu    sync.RWMutex
	byMCP map[string]UserMapping
	path  string
}

func NewUserStore(path string) *UserStore {
	return &UserStore{byMCP: map[string]UserMapping{}, path: path}
}

// LoadUserStore reads and validates the mapping file at path.
func LoadUserStore(path string) (*UserStore, error) {
	s := NewUserStore(path)
	if err := s.Reload(); err != nil {
		return nil, err
	}
	return s, nil
}

// ParseUserMappings validates raw JSON bytes into a token->mapping table.
// Pure function (no file I/O), so it's directly unit-testable.
func ParseUserMappings(data []byte) (map[string]UserMapping, error) {
	var entries []UserMapping
	if err := json.Unmarshal(data, &entries); err != nil {
		return nil, fmt.Errorf("parsing users file: %w", err)
	}
	m := map[string]UserMapping{}
	for _, e := range entries {
		if e.MCPToken == "" || e.LavaURL == "" || e.LavaToken == "" {
			return nil, fmt.Errorf("entry %q missing mcp_token/lava_url/lava_token", e.Name)
		}
		m[e.MCPToken] = e
	}
	return m, nil
}

func (s *UserStore) Reload() error {
	b, err := os.ReadFile(s.path)
	if err != nil {
		return fmt.Errorf("reading users file %s: %w", s.path, err)
	}
	m, err := ParseUserMappings(b)
	if err != nil {
		return err
	}
	s.mu.Lock()
	s.byMCP = m
	s.mu.Unlock()
	return nil
}

func (s *UserStore) Lookup(mcpToken string) (UserMapping, bool) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	u, ok := s.byMCP[mcpToken]
	return u, ok
}
