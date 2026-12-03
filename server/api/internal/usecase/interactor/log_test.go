package interactor

import (
	"context"
	"errors"
	"sync"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	accountsuser "github.com/reearth/reearth-accounts/server/pkg/user"
	"github.com/reearth/reearth-flow/api/internal/adapter"
	"github.com/reearth/reearth-flow/api/internal/usecase/gateway"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/diagnostic"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/job"
	"github.com/reearth/reearth-flow/api/pkg/log"
	"github.com/reearth/reearth-flow/api/pkg/subscription"
	"github.com/reearth/reearth-flow/api/pkg/userfacinglog"
	"github.com/reearth/reearthx/appx"
	"github.com/reearth/reearthx/rerror"
	"github.com/stretchr/testify/assert"
)

type mockLogGateway struct {
	logs []*log.Log
	err  error
}

func (m *mockLogGateway) GetLogs(ctx context.Context, since time.Time, until time.Time, jobID id.JobID) ([]*log.Log, error) {
	return m.logs, m.err
}

func (m *mockLogGateway) GetUserFacingLogs(ctx context.Context, since time.Time, until time.Time, jobID id.JobID) ([]*userfacinglog.UserFacingLog, error) {
	return []*userfacinglog.UserFacingLog{}, nil
}

func (m *mockLogGateway) GetJobCompleteEvent(ctx context.Context, jobID id.JobID) (*gateway.JobCompleteEvent, error) {
	return nil, nil
}

func (m *mockLogGateway) DeleteJobCompleteEvent(ctx context.Context, jobID id.JobID) error {
	return nil
}

func (m *mockLogGateway) GetNodeDiagnostics(ctx context.Context, jobID id.JobID, nodeID string) ([]*diagnostic.Diagnostic, error) {
	return nil, nil
}

func (m *mockLogGateway) GetJobDiagnostics(ctx context.Context, jobID id.JobID) ([]*diagnostic.Diagnostic, error) {
	return nil, nil
}

type mockJobRepo struct {
	job *job.Job
	err error
}

func (m *mockJobRepo) FindByID(ctx context.Context, jobID id.JobID) (*job.Job, error) {
	return m.job, m.err
}

func (m *mockJobRepo) FindByIDs(ctx context.Context, jobIDs id.JobIDList) ([]*job.Job, error) {
	panic("unimplemented")
}

func (m *mockJobRepo) FindByWorkspace(ctx context.Context, workspaceID accountsid.WorkspaceID, p *interfaces.PaginationParam, keyword *string) ([]*job.Job, *interfaces.PageBasedInfo, error) {
	panic("unimplemented")
}

func (m *mockJobRepo) FindByProject(ctx context.Context, projectID id.ProjectID) ([]*job.Job, error) {
	return []*job.Job{m.job}, m.err
}

func (m *mockJobRepo) FindRecentDebugByProject(ctx context.Context, projectID id.ProjectID, since time.Time, limit int) ([]*job.Job, error) {
	return nil, nil
}

func (m *mockJobRepo) Save(ctx context.Context, job *job.Job) error {
	panic("unimplemented")
}

func (m *mockJobRepo) SaveIfNotTerminal(ctx context.Context, job *job.Job) (bool, error) {
	panic("unimplemented")
}

func (m *mockJobRepo) ClaimNotification(context.Context, id.JobID, time.Time, time.Time) (bool, error) {
	panic("unimplemented")
}

func (m *mockJobRepo) MarkNotified(context.Context, id.JobID, time.Time) error {
	panic("unimplemented")
}

func (m *mockJobRepo) Filtered(filter repo.WorkspaceFilter) repo.Job {
	return m
}

func (m *mockJobRepo) Remove(ctx context.Context, jobID id.JobID) error {
	panic("unimplemented")
}

func (m *mockJobRepo) CountRunningByWorkspace(context.Context, accountsid.WorkspaceID, time.Time) (int, error) {
	return 0, nil
}

func (m *mockJobRepo) FindRunningByWorkspace(context.Context, accountsid.WorkspaceID, time.Time) ([]*job.Job, error) {
	return nil, nil
}

func (m *mockJobRepo) FindByScheduledRun(_ context.Context, _ job.ScheduledRun) (*job.Job, error) {
	return nil, rerror.ErrNotFound
}

func (m *mockJobRepo) SaveIfRunningBelow(ctx context.Context, j *job.Job, _ int, _ time.Time) error {
	return m.Save(ctx, j)
}

func (m *mockJobRepo) RemoveByProject(ctx context.Context, projectID id.ProjectID) error {
	return nil
}

func TestNewLogInteractor(t *testing.T) {
	t.Run("successfully create LogInteractor", func(t *testing.T) {
		redisMock := &mockLogGateway{}
		jobRepoMock := &mockJobRepo{}
		mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
			return true, nil
		})
		li := NewLogInteractor(redisMock, jobRepoMock, mockPermissionCheckerTrue)
		assert.NotNil(t, li)
	})
}

func TestLogInteractor_GetLogs(t *testing.T) {
	mockAuthInfo := &appx.AuthInfo{
		Token: "token",
	}
	mockUser := accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild()

	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	nodeID := log.NodeID(id.NewNodeID())
	jobID := id.NewJobID()
	redisLogs := []*log.Log{
		log.NewLog(jobID, &nodeID, time.Now(), log.LevelInfo, "redis log 1"),
		log.NewLog(jobID, &nodeID, time.Now(), log.LevelInfo, "redis log 2"),
	}
	redisMock := &mockLogGateway{logs: redisLogs}
	jobRepoMock := &mockJobRepo{}
	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})

	t.Run("get Redis logs", func(t *testing.T) {
		li := NewLogInteractor(redisMock, jobRepoMock, mockPermissionCheckerTrue)

		since := time.Now().Add(-30 * time.Minute)
		out, err := li.GetLogs(ctx, since, id.NewJobID())
		assert.NoError(t, err)
		assert.Equal(t, redisLogs, out)
	})

	t.Run("redis error", func(t *testing.T) {
		brokenRedis := &mockLogGateway{err: errors.New("redis error")}
		li := NewLogInteractor(brokenRedis, jobRepoMock, mockPermissionCheckerTrue)

		since := time.Now()
		out, err := li.GetLogs(ctx, since, id.NewJobID())
		assert.Nil(t, out)
		assert.Error(t, err)
		assert.Contains(t, err.Error(), "failed to get logs from Redis")
	})

	t.Run("redis gateway is nil", func(t *testing.T) {
		li := NewLogInteractor(nil, jobRepoMock, mockPermissionCheckerTrue)
		since := time.Now().Add(-30 * time.Minute)
		out, err := li.GetLogs(ctx, since, jobID)
		assert.Nil(t, out)
		assert.Error(t, err)
		assert.Contains(t, err.Error(), "logsGatewayRedis is nil")
	})
}

func TestLogInteractor_SubscribeInitialLogs(t *testing.T) {
	jobID := id.NewJobID()
	nodeID := log.NodeID(id.NewNodeID())
	initialLog := log.NewLog(jobID, &nodeID, time.Now(), log.LevelInfo, "initial log")
	redisMock := &mockLogGateway{
		logs: []*log.Log{initialLog},
	}
	jobRepoMock := &mockJobRepo{}
	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})
	li := NewLogInteractor(redisMock, jobRepoMock, mockPermissionCheckerTrue)

	mockAuthInfo := &appx.AuthInfo{
		Token: "token",
	}
	mockUser := accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild()

	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	ch, err := li.Subscribe(ctx, jobID)
	assert.NoError(t, err)

	select {
	case logEntry := <-ch:
		assert.Equal(t, initialLog, logEntry)
	case <-time.After(500 * time.Millisecond):
		t.Fatalf("Timeout waiting for initial log notification")
	}

	li.Unsubscribe(jobID, ch)
}

func TestLogInteractor_Unsubscribe(t *testing.T) {
	redisMock := &mockLogGateway{}
	jobRepoMock := &mockJobRepo{}
	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})
	liInterface := NewLogInteractor(redisMock, jobRepoMock, mockPermissionCheckerTrue)
	li, ok := liInterface.(*LogInteractor)
	if !ok {
		t.Fatal("expected *LogInteractor")
	}
	jobID := id.NewJobID()

	mockAuthInfo := &appx.AuthInfo{
		Token: "token",
	}
	mockUser := accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild()

	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	ch, err := liInterface.Subscribe(ctx, jobID)
	if err != nil {
		t.Fatal(err)
	}

	li.Unsubscribe(jobID, ch)

	testLog2 := log.NewLog(jobID, nil, time.Now(), log.LevelInfo, "test log 2")
	li.subscriptions.Notify(jobID.String(), []*log.Log{testLog2})

	select {
	case l, ok := <-ch:
		if ok && l != nil {
			t.Fatalf("Channel received a non-nil log after unsubscription: %v", l)
		}
	case <-time.After(100 * time.Millisecond):
	}
}

func TestLogInteractor_StopsMonitoringWhenJobCompleted(t *testing.T) {
	completedJob, err := job.New().
		NewID().
		Deployment(id.NewDeploymentID().Ref()).
		Workspace(accountsid.NewWorkspaceID()).
		Status(job.StatusCompleted).
		StartedAt(time.Now()).
		Build()
	if err != nil {
		t.Fatal(err)
	}

	redisMock := &mockLogGateway{
		logs: []*log.Log{
			log.NewLog(completedJob.ID(), nil, time.Now(), log.LevelInfo, "test log"),
		},
	}

	jobRepoMock := &mockJobRepo{
		job: completedJob,
	}

	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})

	li := NewLogInteractor(redisMock, jobRepoMock, mockPermissionCheckerTrue)

	mockAuthInfo := &appx.AuthInfo{
		Token: "token",
	}
	mockUser := accountsuser.New().NewID().Name("test").Email("test@example.com").MustBuild()

	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	t.Run("monitoring stops when job is completed", func(t *testing.T) {
		ctx, cancel := context.WithTimeout(ctx, 2*time.Second)
		defer cancel()

		done := make(chan bool)
		go func() {
			li.(*LogInteractor).runLogMonitoringLoop(ctx, completedJob.ID(), time.Now().Add(-1*time.Hour))
			done <- true
		}()

		select {
		case <-done:
		case <-time.After(5 * time.Second):
			t.Fatal("Log monitoring loop did not stop when job was completed")
		}
	})
}

// TestLogInteractor_SecondSubscriberDoesNotStartSecondPoller pins the fix: with
// a container built once at boot, the same LogInteractor (and its watchers map)
// is shared by every request. Two subscribers on the same job must collapse
// onto one background poller, not each start their own.
func TestLogInteractor_SecondSubscriberDoesNotStartSecondPoller(t *testing.T) {
	runningJob, err := job.New().
		NewID().
		Deployment(id.NewDeploymentID().Ref()).
		Workspace(accountsid.NewWorkspaceID()).
		Status(job.StatusRunning).
		StartedAt(time.Now()).
		Build()
	if err != nil {
		t.Fatal(err)
	}

	jobID := runningJob.ID()
	redisMock := &mockLogGateway{}
	jobRepoMock := &mockJobRepo{job: runningJob}
	mockPermissionCheckerTrue := NewMockPermissionChecker(func(ctx context.Context, resource, action string) (bool, error) {
		return true, nil
	})

	liInterface := NewLogInteractor(redisMock, jobRepoMock, mockPermissionCheckerTrue)
	li, ok := liInterface.(*LogInteractor)
	if !ok {
		t.Fatal("expected *LogInteractor")
	}

	mockAuthInfo := &appx.AuthInfo{Token: "token"}
	mockUser := accountsuser.New().NewID().Name("hoge").Email("abc@bb.cc").MustBuild()
	ctx := context.Background()
	ctx = adapter.AttachAuthInfo(ctx, mockAuthInfo)
	ctx = adapter.AttachUser(ctx, mockUser)

	// Two "requests" subscribing to the same running job concurrently, as
	// happens once every request shares the same interactor instance.
	var wg sync.WaitGroup
	chans := make([]chan *log.Log, 2)
	errs := make([]error, 2)
	for i := range chans {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			ch, err := liInterface.Subscribe(ctx, jobID)
			chans[i] = ch
			errs[i] = err
		}(i)
	}
	wg.Wait()

	for i, err := range errs {
		if err != nil {
			t.Fatalf("Subscribe(%d) returned error: %v", i, err)
		}
	}

	li.mu.Lock()
	watcherCount := len(li.watchers)
	li.mu.Unlock()
	assert.Equal(t, 1, watcherCount, "expected exactly one poller for the job, got %d", watcherCount)

	li.Unsubscribe(jobID, chans[0])
	li.Unsubscribe(jobID, chans[1])
	li.stopWatchingLogs(jobID.String())
}

func TestLogInteractor_FlushFinalLogs(t *testing.T) {
	t.Parallel()

	jobID := id.NewJobID()
	finalLog := log.NewLog(jobID, nil, time.Now(), log.LevelInfo, "final log")

	t.Run("notifies subscribers with final logs on terminal state", func(t *testing.T) {
		t.Parallel()

		redisMock := &mockLogGateway{logs: []*log.Log{finalLog}}
		li := &LogInteractor{
			logsGatewayRedis:  redisMock,
			subscriptions:     subscription.NewLogManager(),
			permissionChecker: NewMockPermissionChecker(func(_ context.Context, _, _ string) (bool, error) { return true, nil }),
		}

		ch := li.subscriptions.Subscribe(jobID.String())
		li.flushFinalLogs(context.Background(), jobID.String(), jobID, time.Now().Add(-time.Minute))

		select {
		case got := <-ch:
			assert.Equal(t, finalLog, got)
		case <-time.After(500 * time.Millisecond):
			t.Fatal("subscriber did not receive final log")
		}

		select {
		case extra, ok := <-ch:
			if ok && extra != nil {
				t.Fatalf("received unexpected second message: %v", extra)
			}
		default:
		}
	})

	t.Run("does not notify when final fetch returns no logs", func(t *testing.T) {
		t.Parallel()

		redisMock := &mockLogGateway{logs: []*log.Log{}}
		li := &LogInteractor{
			logsGatewayRedis:  redisMock,
			subscriptions:     subscription.NewLogManager(),
			permissionChecker: NewMockPermissionChecker(func(_ context.Context, _, _ string) (bool, error) { return true, nil }),
		}

		ch := li.subscriptions.Subscribe(jobID.String())
		li.flushFinalLogs(context.Background(), jobID.String(), jobID, time.Now().Add(-time.Minute))

		select {
		case msg, ok := <-ch:
			if ok && msg != nil {
				t.Fatalf("expected no notification but got: %v", msg)
			}
		case <-time.After(100 * time.Millisecond):
		}
	})
}
