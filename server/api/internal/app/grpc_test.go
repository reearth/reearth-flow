package app

import (
	"context"
	"testing"

	flowv1 "github.com/reearth/reearth-proto/gen/go/flow/v1"
	"github.com/stretchr/testify/assert"
	"google.golang.org/grpc"
	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"
)

// A call without a user-id never looks a user up, so the config is not used.
func TestUnaryAttachUserInterceptor_NoUserID(t *testing.T) {
	interceptor := unaryAttachUserInterceptor(&ServerConfig{})
	call := func(method string) (called bool, err error) {
		_, err = interceptor(context.Background(), nil, &grpc.UnaryServerInfo{FullMethod: method},
			func(context.Context, any) (any, error) {
				called = true
				return nil, nil
			})
		return called, err
	}

	for _, method := range []string{
		flowv1.ReEarthFlow_ListProjects_FullMethodName,
		flowv1.ReEarthFlow_ListPublicProjects_FullMethodName,
		flowv1.ReEarthFlow_GetProject_FullMethodName,
		flowv1.ReEarthFlow_ListProjectVariables_FullMethodName,
	} {
		called, err := call(method)
		assert.NoError(t, err, method)
		assert.True(t, called, "%s reads public projects without a user", method)
	}

	for _, method := range []string{
		flowv1.ReEarthFlow_CreateProject_FullMethodName,
		flowv1.ReEarthFlow_SetProjectStar_FullMethodName,
		flowv1.ReEarthFlow_ListTriggers_FullMethodName,
		flowv1.ReEarthFlow_RunTrigger_FullMethodName,
	} {
		called, err := call(method)
		assert.Equal(t, codes.Unauthenticated, status.Code(err), method)
		assert.False(t, called, "%s needs a user", method)
	}
}
