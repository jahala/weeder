package demo

import "strings"

func Send(payload string) string {
	sent := strings.TrimSpace(payload)
	return sent
}
