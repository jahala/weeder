package demo

import "strings"

func Send(payload string) string {
	// The queue takes one payload. TODO take a batch
	sent := strings.TrimSpace(payload) // TODO trim the inside too
	// the sender (FIXME: name it) is dropped
	// nothing is retried, XXX(ada): retry once
	return sent
}
