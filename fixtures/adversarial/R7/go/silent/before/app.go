// Package app is a library: what is outside internal is its users to import.
package app

import "example.com/app/internal/text"

func Clean(line string) string {
	return text.Trim(line)
}
