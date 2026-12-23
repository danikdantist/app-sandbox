package draw

import "sync"

// outboxCapacity is how many deliveries may wait for one player before the room gives up on that player.
const outboxCapacity = 256

// outbox is the queue of one player. The room pushes into it while holding its lock and never waits;
// one goroutine delivers the items in order, so a slow player only delays its own queue.
type outbox struct {
	queue    chan func()
	done     chan struct{}
	stopOnce sync.Once
}

func newOutbox() *outbox {
	o := &outbox{queue: make(chan func(), outboxCapacity), done: make(chan struct{})}
	go o.run()
	return o
}

// push queues deliver without waiting. It reports false when the queue is full.
func (o *outbox) push(deliver func()) bool {
	select {
	case o.queue <- deliver:
		return true
	default:
		return false
	}
}

// stop ends delivery. Items still queued are discarded.
func (o *outbox) stop() {
	o.stopOnce.Do(func() { close(o.done) })
}

func (o *outbox) run() {
	for {
		select {
		case deliver := <-o.queue:
			deliver()
		case <-o.done:
			return
		}
	}
}
