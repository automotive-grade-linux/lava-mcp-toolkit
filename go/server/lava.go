// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"
)

// LavaClient talks to a LAVA instance's REST API (v0.2).
type LavaClient struct {
	BaseURL string
	Token   string
	HTTP    *http.Client
}

func NewLavaClient(baseURL, token string) *LavaClient {
	return &LavaClient{
		BaseURL: strings.TrimRight(baseURL, "/"),
		Token:   token,
		HTTP:    &http.Client{Timeout: 30 * time.Second},
	}
}

// BuildURL constructs the full request URL for a given path + query. Pure and
// independently testable: no network involved.
func (c *LavaClient) BuildURL(path string, query map[string]string) (string, error) {
	if !strings.HasPrefix(path, "/") {
		path = "/" + path
	}
	u, err := url.Parse(c.BaseURL + "/api/v0.2" + path)
	if err != nil {
		return "", err
	}
	if len(query) > 0 {
		q := u.Query()
		for k, v := range query {
			if v != "" {
				q.Set(k, v)
			}
		}
		u.RawQuery = q.Encode()
	}
	return u.String(), nil
}

// Do performs the HTTP call and returns (status, body, error).
func (c *LavaClient) Do(method, path string, query map[string]string, body interface{}) (int, []byte, error) {
	fullURL, err := c.BuildURL(path, query)
	if err != nil {
		return 0, nil, err
	}

	var reader io.Reader
	if body != nil {
		b, err := json.Marshal(body)
		if err != nil {
			return 0, nil, err
		}
		reader = bytes.NewReader(b)
	}

	req, err := http.NewRequest(method, fullURL, reader)
	if err != nil {
		return 0, nil, err
	}
	req.Header.Set("Authorization", "Token "+c.Token)
	req.Header.Set("Accept", "application/json")
	if body != nil {
		req.Header.Set("Content-Type", "application/json")
	}

	resp, err := c.HTTP.Do(req)
	if err != nil {
		return 0, nil, err
	}
	defer resp.Body.Close()
	respBody, err := io.ReadAll(resp.Body)
	if err != nil {
		return 0, nil, err
	}
	return resp.StatusCode, respBody, nil
}

// FormatResult renders an HTTP outcome as the text handed back to the model,
// plus whether it should be flagged as an error. Pure function, easy to test.
func FormatResult(status int, body []byte, err error) (string, bool) {
	if err != nil {
		return "request error: " + err.Error(), true
	}
	return fmt.Sprintf("HTTP %d\n%s", status, string(body)), status >= 400
}
