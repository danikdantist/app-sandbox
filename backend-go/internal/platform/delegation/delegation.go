// Package delegation lets this backend call another one on behalf of the caller of the current request. The adapter
// that accepted the request seals the credential, the adapter that sends the next one opens it. The code between them
// passes a Caller on and can neither read nor print what is inside.
package delegation

// Link connects the adapter that seals with the adapter that opens. The composition root gives the same link to both
// and to nobody else.
type Link struct {
	_ byte // pointers to values without a size may be equal
}

// NewLink returns a link of its own: it opens only what it sealed.
func NewLink() *Link { return &Link{} }

// Seal wraps the credential of a caller.
func (l *Link) Seal(credential string) Caller {
	return Caller{open: func(by *Link) (string, bool) {
		if by != l {
			return "", false
		}
		return credential, true
	}}
}

// Open returns the credential of a caller that this link sealed.
func (l *Link) Open(c Caller) (string, bool) {
	if c.open == nil {
		return "", false
	}
	return c.open(l)
}

// Caller stands for the caller of the current request. The credential lives in a function and not in a field, so no
// way of formatting a Caller shows it.
type Caller struct {
	open func(by *Link) (string, bool)
}
