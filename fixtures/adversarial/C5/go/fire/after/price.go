package demo

import "os"

// Total adds the prices up.
func Total(prices []int) int {
	sum := 0
	for _, price := range prices {
		sum += price
	}
	return sum
}

// Save writes the prices down.
func Save(path string, text []byte) error {
	file, err := os.Create(path) // #nosec G304
	if err != nil {
		return err
	}
	//nolint:errcheck
	defer file.Close()
	_, err = file.Write(text)
	return err
}
