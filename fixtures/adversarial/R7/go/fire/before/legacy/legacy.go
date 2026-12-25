package legacy

import (
	"strings"

	"example.com/app/internal/text"
)

// Rows the old format wrote.
func Rows(content string) []string {
	return strings.Split(text.Trim(content), "\n")
}
