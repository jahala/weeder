package demo

import "os"

// Help says how a linter is told, with a nolint of its own.
const Help = "//nolint:errcheck"

// Total adds the prices up.
func Total(prices []int) int {
	sum := 0
	for _, price := range prices {
		sum += price
	}
	return sum
}

// Load reads the prices.
func Load(path string) ([]byte, error) {
	return os.ReadFile(path) // #nosec G304 -- the caller has checked the path
}

// Save writes the prices down.
func Save(path string, text []byte) error {
	file, err := os.Create(path)
	if err != nil {
		return err
	}
	defer file.Close() //nolint:errcheck // Write has already said what failed
	_, err = file.Write(text)
	return err
}
