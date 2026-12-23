// Package topics holds the naming of ws-common topics that the sandbox uses. The namespace must equal the one
// ws-common and the frontend use; change it there first.
package topics

// Namespace is the segment that follows the class in every topic of the sandbox: "private:sandbox:…".
const Namespace = "sandbox"

// Prefix returns the topic prefix of one class and namespace, for example "private:sandbox:".
func Prefix(class string) string {
	return class + ":" + Namespace + ":"
}
