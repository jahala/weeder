package parse

import (
	"strings"

	"example.com/app/internal/text"
)

func Parse(line string) []string {
	return strings.Split(text.Trim(line), ",")
}
