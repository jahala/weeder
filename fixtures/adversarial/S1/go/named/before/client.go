package demo

import "strings"

func Known(text string) bool {
	return strings.HasPrefix(text, "select")
}
