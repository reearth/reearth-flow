package notification

import (
	"encoding/json"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func TestPayload_FailureReason(t *testing.T) {
	t.Parallel()

	failed, err := json.Marshal(Payload{RunID: "r1", Status: "failed", FailureReason: "Quality check failed."})
	require.NoError(t, err)
	assert.Contains(t, string(failed), `"failureReason":"Quality check failed."`)

	succeeded, err := json.Marshal(Payload{RunID: "r1", Status: "succeeded"})
	require.NoError(t, err)
	assert.NotContains(t, string(succeeded), "failureReason")
}
