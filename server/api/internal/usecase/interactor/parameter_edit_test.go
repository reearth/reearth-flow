package interactor

import (
	"context"
	"testing"
	"time"

	accountsid "github.com/reearth/reearth-accounts/server/pkg/id"
	"github.com/reearth/reearth-flow/api/internal/usecase/interfaces"
	"github.com/reearth/reearth-flow/api/internal/usecase/repo"
	"github.com/reearth/reearth-flow/api/pkg/id"
	"github.com/reearth/reearth-flow/api/pkg/parameter"
	"github.com/reearth/reearth-flow/api/pkg/project"
	"github.com/reearth/reearthx/rerror"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

// editCountingProjectRepo counts RecordEdit calls on the wrapped repo.
type editCountingProjectRepo struct {
	repo.Project
	edits int
}

func (r *editCountingProjectRepo) RecordEdit(ctx context.Context, pid id.ProjectID, at time.Time, by *accountsid.UserID) error {
	r.edits++
	return r.Project.RecordEdit(ctx, pid, at, by)
}

type parameterEditTest struct {
	before  time.Time
	i       interfaces.Parameter
	ctx     context.Context
	r       *repo.Container
	counter *editCountingProjectRepo
	params  []*parameter.Parameter
	pid     id.ProjectID
}

// setupParameterEditTest declares variables "a" and "b", then resets the
// project to an hour-old edit by nobody and zeroes the edit counter.
func setupParameterEditTest(t *testing.T) *parameterEditTest {
	t.Helper()
	_, ctx, r, pid := setupParameterInteractor()

	counter := &editCountingProjectRepo{Project: r.Project}
	r.Project = counter
	i := NewParameter(r, NewMockPermissionChecker(func(context.Context, string, string) (bool, error) {
		return true, nil
	}))

	var params []*parameter.Parameter
	for _, name := range []string{"a", "b"} {
		p, err := i.DeclareParameter(ctx, interfaces.DeclareParameterParam{ProjectID: pid, Name: name, Type: parameter.TypeText})
		require.NoError(t, err)
		params = append(params, p)
	}

	prj, err := r.Project.FindByID(ctx, pid)
	require.NoError(t, err)
	before := time.Now().Add(-time.Hour)
	require.NoError(t, r.Project.Save(ctx, project.New().ID(pid).Workspace(prj.Workspace()).Name(prj.Name()).UpdatedAt(before).MustBuild()))
	counter.edits = 0

	return &parameterEditTest{i: i, ctx: ctx, r: r, pid: pid, counter: counter, params: params, before: before}
}

func (tt *parameterEditTest) assertEditedOnce(t *testing.T) {
	t.Helper()
	prj, err := tt.r.Project.FindByID(tt.ctx, tt.pid)
	require.NoError(t, err)
	assert.True(t, prj.UpdatedAt().After(tt.before), "updatedAt should move forward")
	assert.Equal(t, callerID(tt.ctx), prj.UpdatedBy())
	assert.Equal(t, 1, tt.counter.edits)
}

func (tt *parameterEditTest) assertNotEdited(t *testing.T) {
	t.Helper()
	prj, err := tt.r.Project.FindByID(tt.ctx, tt.pid)
	require.NoError(t, err)
	assert.True(t, prj.UpdatedAt().Equal(tt.before), "updatedAt should not move")
	assert.Nil(t, prj.UpdatedBy())
}

func TestParameter_MutationsRecordProjectEdit(t *testing.T) {
	t.Parallel()

	cases := []struct {
		run  func(tt *parameterEditTest) error
		name string
	}{
		{name: "declare", run: func(tt *parameterEditTest) error {
			_, err := tt.i.DeclareParameter(tt.ctx, interfaces.DeclareParameterParam{ProjectID: tt.pid, Name: "c", Type: parameter.TypeText})
			return err
		}},
		{name: "update", run: func(tt *parameterEditTest) error {
			_, err := tt.i.UpdateParameter(tt.ctx, interfaces.UpdateParameterParam{ParamID: tt.params[0].ID(), NameValue: "renamed", TypeValue: parameter.TypeText})
			return err
		}},
		{name: "reorder", run: func(tt *parameterEditTest) error {
			_, err := tt.i.UpdateParameterOrder(tt.ctx, interfaces.UpdateParameterOrderParam{ProjectID: tt.pid, ParamID: tt.params[0].ID(), NewIndex: 1})
			return err
		}},
		{name: "remove", run: func(tt *parameterEditTest) error {
			_, err := tt.i.RemoveParameter(tt.ctx, tt.params[0].ID())
			return err
		}},
		{name: "remove several", run: func(tt *parameterEditTest) error {
			_, err := tt.i.RemoveParameters(tt.ctx, id.ParameterIDList{tt.params[0].ID(), tt.params[1].ID()})
			return err
		}},
		{name: "batch of every kind", run: func(tt *parameterEditTest) error {
			_, err := tt.i.UpdateParameters(tt.ctx, interfaces.UpdateParametersParam{
				ProjectID: tt.pid,
				Creates:   []interfaces.DeclareParameterParam{{Name: "c", Type: parameter.TypeText}},
				Updates:   []interfaces.UpdateParameterParam{{ParamID: tt.params[0].ID(), NameValue: "renamed", TypeValue: parameter.TypeText}},
				Deletes:   id.ParameterIDList{tt.params[1].ID()},
				Reorders:  []interfaces.UpdateParameterOrderParam{{ParamID: tt.params[0].ID(), NewIndex: 1}},
			})
			return err
		}},
	}

	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			t.Parallel()
			tt := setupParameterEditTest(t)
			require.NoError(t, c.run(tt))
			tt.assertEditedOnce(t)
		})
	}
}

func TestParameter_RefusedOrEmptyMutationsDoNotRecordProjectEdit(t *testing.T) {
	t.Parallel()

	t.Run("duplicate name", func(t *testing.T) {
		t.Parallel()
		tt := setupParameterEditTest(t)
		_, err := tt.i.DeclareParameter(tt.ctx, interfaces.DeclareParameterParam{ProjectID: tt.pid, Name: "a", Type: parameter.TypeText})
		assert.ErrorIs(t, err, interfaces.ErrDuplicateParameterName)
		tt.assertNotEdited(t)
	})

	t.Run("batch with a duplicate name", func(t *testing.T) {
		t.Parallel()
		tt := setupParameterEditTest(t)
		_, err := tt.i.UpdateParameters(tt.ctx, interfaces.UpdateParametersParam{
			ProjectID: tt.pid,
			Creates:   []interfaces.DeclareParameterParam{{Name: "b", Type: parameter.TypeText}},
		})
		assert.ErrorIs(t, err, interfaces.ErrDuplicateParameterName)
		tt.assertNotEdited(t)
	})

	t.Run("batch deleting another project's variable", func(t *testing.T) {
		t.Parallel()
		tt := setupParameterEditTest(t)
		prj, err := tt.r.Project.FindByID(tt.ctx, tt.pid)
		require.NoError(t, err)
		other := project.New().NewID().Workspace(prj.Workspace()).Name("other").UpdatedAt(tt.before).MustBuild()
		require.NoError(t, tt.r.Project.Save(tt.ctx, other))
		foreign, err := tt.i.DeclareParameter(tt.ctx, interfaces.DeclareParameterParam{ProjectID: other.ID(), Name: "area", Type: parameter.TypeText})
		require.NoError(t, err)

		_, err = tt.i.UpdateParameters(tt.ctx, interfaces.UpdateParametersParam{
			ProjectID: tt.pid,
			Creates:   []interfaces.DeclareParameterParam{{Name: "c", Type: parameter.TypeText}},
			Deletes:   id.ParameterIDList{foreign.ID()},
		})

		assert.ErrorIs(t, err, rerror.ErrNotFound)
		got, err := tt.i.Fetch(tt.ctx, id.ParameterIDList{foreign.ID()})
		require.NoError(t, err)
		assert.NotNil(t, (*got)[0], "the other project's variable should remain")
		params, err := tt.i.FetchByProject(tt.ctx, tt.pid)
		require.NoError(t, err)
		assert.Len(t, *params, 2, "the batch's create should not run")
		tt.assertNotEdited(t)
	})

	t.Run("empty batch", func(t *testing.T) {
		t.Parallel()
		tt := setupParameterEditTest(t)
		_, err := tt.i.UpdateParameters(tt.ctx, interfaces.UpdateParametersParam{ProjectID: tt.pid})
		require.NoError(t, err)
		tt.assertNotEdited(t)
		assert.Zero(t, tt.counter.edits)
	})
}
