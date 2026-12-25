package demo

import "strings"

type Node interface{}

type TODO struct{}

type Query struct{ Text string }

// Read turns a statement with no node of its own into a TODO and keeps it.
func Read(text string) Node {
	if strings.HasPrefix(text, "select") {
		return &Query{Text: text}
	}
	return &TODO{}
}

// Known says whether a node (Query, TODO) is one the reader has. Only `TODO:` is not.
func Known(text string) bool {
	_, unread := Read(text).(*TODO)
	return !unread
}
