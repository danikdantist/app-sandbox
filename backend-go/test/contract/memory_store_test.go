package contract_test

import (
	"testing"

	"dim/app-sandbox-backend/internal/modules/chat"
)

func TestMemoryStoreHonoursTheChatStoreContract(t *testing.T) {
	runChatStoreSuite(t, func(t *testing.T) chat.Store {
		t.Helper()
		return chat.NewMemoryStore()
	})
}
