package demo

func Send(payload string) string {
	return post(payload)
}

// TODO: retry once when the queue is full
func post(payload string) string {
	return payload + "\n"
}
