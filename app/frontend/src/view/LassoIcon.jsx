// The icon of the lasso: a loop drawn by hand, its start a dot the line comes back to, in the weight of
// the outlined icons beside it (Material's icons hold none).
import SvgIcon from '@mui/material/SvgIcon';

export function LassoIcon(props) {
  return (
    <SvgIcon {...props}>
      <g fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
        <path d="M7.2 17.6C4.3 16.4 2.9 14 3.4 11.3 4.1 7.3 8.6 4.2 13.4 4.6c4.4.4 7.6 3.3 7.2 6.8-.4 3.6-4.6 6.3-9.3 6.4-1.3 0-2.6-.1-3.6-.4" />
        <path d="M7.4 17.4c-.6 1.3-.4 2.6.6 3.4" />
      </g>
      <circle cx="7.3" cy="17.5" r="1.7" fill="currentColor" />
    </SvgIcon>
  );
}
