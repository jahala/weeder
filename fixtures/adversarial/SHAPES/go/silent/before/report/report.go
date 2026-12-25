package report

import "example.com/app/clock"

func Stamp(title string) string {
	return title + clock.Now().String()
}
