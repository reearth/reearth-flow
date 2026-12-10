package gql

import (
	"context"

	"github.com/reearth/reearth-flow/api/internal/adapter/gql/gqlmodel"
	"github.com/reearth/reearth-flow/api/pkg/id"
)

type subscriptionResolver struct{ *Resolver }

func (r *subscriptionResolver) JobStatus(ctx context.Context, jobID gqlmodel.ID) (<-chan gqlmodel.JobStatus, error) {
	jID, err := id.JobIDFrom(string(jobID))
	if err != nil {
		return nil, err
	}

	statusCh, err := usecases(ctx).Job.Subscribe(ctx, jID)
	if err != nil {
		return nil, err
	}

	resultCh := make(chan gqlmodel.JobStatus)

	go func() {
		defer close(resultCh)
		defer usecases(ctx).Job.Unsubscribe(jID, statusCh)

		for {
			select {
			case <-ctx.Done():
				return
			case status, ok := <-statusCh:
				if !ok {
					return
				}
				res := gqlmodel.JobStatus(status)
				resultCh <- res
			}
		}
	}()

	return resultCh, nil
}

func (r *subscriptionResolver) Logs(ctx context.Context, jobID gqlmodel.ID) (<-chan *gqlmodel.Log, error) {
	jid, err := id.JobIDFrom(string(jobID))
	if err != nil {
		return nil, err
	}

	logsCh, err := usecases(ctx).Log.Subscribe(ctx, jid)
	if err != nil {
		return nil, err
	}

	resultCh := make(chan *gqlmodel.Log)

	go func() {
		defer close(resultCh)
		defer usecases(ctx).Log.Unsubscribe(jid, logsCh)

		for {
			select {
			case <-ctx.Done():
				return
			case log, ok := <-logsCh:
				if !ok {
					return
				}
				select {
				case resultCh <- gqlmodel.ToLog(log):
				case <-ctx.Done():
					return
				}
			}
		}
	}()

	return resultCh, nil
}

func (r *subscriptionResolver) UserFacingLogs(ctx context.Context, jobID gqlmodel.ID) (<-chan *gqlmodel.UserFacingLog, error) {
	jid, err := id.JobIDFrom(string(jobID))
	if err != nil {
		return nil, err
	}

	logsCh, err := usecases(ctx).UserFacingLog.Subscribe(ctx, jid)
	if err != nil {
		return nil, err
	}

	resultCh := make(chan *gqlmodel.UserFacingLog)

	go func() {
		defer close(resultCh)
		defer usecases(ctx).UserFacingLog.Unsubscribe(jid, logsCh)

		for {
			select {
			case <-ctx.Done():
				return
			case log, ok := <-logsCh:
				if !ok {
					return
				}
				select {
				case resultCh <- gqlmodel.ToUserFacingLog(log):
				case <-ctx.Done():
					return
				}
			}
		}
	}()

	return resultCh, nil
}
